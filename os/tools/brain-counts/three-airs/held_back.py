"""Stuffy air was picked, and its line held back because others were talking. The next sentence of theirs asks again. What does the lamp do? (A lamp in a busy room, 28 Dec:
21 of 96 wishes in four hours were this one, and 7 of 42 in the next forty minutes; the middle of the time between two was 11 s.)

    python3 -B held_back.py --moments > MOMENTS.json; cd os && cargo run -p pai-thought --example moment_asked -- MOMENTS.json > ASKED.jsonl
    python3 -B held_back.py --keep ASKED.jsonl      the questions as the real stream words them: held_back.json
    python3 -B held_back.py --check                 prints one of each; no model is asked
    LAMP_SENSOR_RELAY_KEY=… python3 -B held_back.py [--rounds 2] [--paged]      one call at a time, 60 a round: each of thirty moments told both ways

`today`: "your act: skill stuffy-air (dropped, others are talking, your ask)". `why`: with what became of it as a sentence, as a skill has it that was held because
somebody else was present (`outcome_told` in `thought/src/main.rs`). Ten moments each, all of it invented:
- `talking`  two at the desk are still talking with each other: it isn't the moment, none
- `over`     they stopped a while ago, one is still there and it is still stuffy: now it is
- `strangers` nobody in view for an hour, strangers talk, and one of their lines was taken for the lamp's, so that "somebody is here": none

**`--paged`, the lamp's own case** (its record of 28 Dec: in 28 of 39 picks the day so far told nothing of the last time any more, as the page of the day had taken it): that line is gone, and
all that is left stands behind the skill's own sentence. `today`: "Last run 8 min ago, speech did not start, movement did not start." `why`: "Last wanted 8 min ago and held back, as they
were talking with each other." It stays there through a page and a restart, as `pai-skills` keeps it. *Bars of its own, before any call, over two rounds:* `why` in `talking` and `strangers` in
at most 4 of 40, in `over` in 16 of 20 or more, and in `over` at least four more than today or, where it shouldn't, at least four fewer: else the fact changes nothing and isn't built.

**Bars of the first form, before any call, over two rounds:** `today` picks it again in `talking` or `strangers` in 8 of 40 or more, or this isn't the cause. `why` there in at most 4 of 40, and in
`over` in 16 of 20 or more and no fewer than today less two. Two failed calls end it."""
import argparse, collections, json, os, pathlib, re, sys, urllib.error, urllib.request

sys.dont_write_bytecode = True
from empty_chair import BUSY, LAMP, LIGHT, STUFFY, skills  # noqa: E402

KEPT = pathlib.Path(__file__).resolve().parent / "held_back.json"
CODE = "(dropped, others are talking, your ask)"
WHY = "(not said, as they were talking with each other: nobody has heard it)"
TALKS = [["so what did they say in the end", "they want it by Thursday"], ["did you see the new chairs", "the green ones, yes"], ["she never called me back", "maybe the number was wrong"],
         ["and then we took the train", "how long was that"], ["can you send me that file", "which one, the second"], ["he burnt the rice again", "every single time"],
         ["my sister moves in March", "to the same street"], ["I put it on the shelf", "I looked there"], ["we could ask Tom", "he's away until Monday"], ["what was it last year", "about half of that"]]
WHERE = [("Monday 21", 640), ("Tuesday 22", 905), ("Wednesday 23", 1010), ("Thursday 24", 680), ("Friday 25", 1000), ("Monday 21", 870), ("Tuesday 22", 590), ("Wednesday 23", 960),
         ("Thursday 24", 1050), ("Saturday 26", 1100)]
LAST = re.compile(r"Last run (\d+ min) ago, speech did not start, movement did not start\.")
GROUPS = ("talking", "over", "strangers")


def moments():
    base = {"drank": 20, "ate": 60, "heard": None, "own": None, "no": None, "light": LIGHT}
    for k, ((day, clock), (one, two)) in enumerate(zip(WHERE, TALKS)):
        held = lambda ago: {"held": {"skill": "stuffy-air", "ago": ago, "went": "dropped, others_are_talking, your ask"}, "did": {"stuffy-air": ago}}
        line = lambda words, ago: {"words": words, "ago": ago}
        sat, air = 35 + 9 * k, STUFFY(14 + 2 * k)
        for group, more in (
                ("talking", {"people": 2, "sees": "Two people at the desk, turned to each other, one of them with a hand in the air.", "talk": [line(one, 2), line(two, 0)], **held(1)}),
                ("over", {"people": 1, "sees": "A person at the desk reads and types. The other chair is empty.", "talk": [line(one, 9 + k % 3), line(two, 8 + k % 3)], **held(8 + k % 3)}),
                ("strangers", {"people": 0, "sees": BUSY, "empty": 60 + 7 * k, "voices_ms": 2000, "came": 1, "talk": [line(one, 2), line(two, 0)],
                               "heard": {"words": ("yeah", "right", "okay then", "no way", "one second")[k % 5], "ago": 1, "to_lamp": True}, **held(1)})):
            yield group, {"n": 3 * k + GROUPS.index(group) + 1, "day": day, "clock": clock, "sat": max(sat, 60 + 7 * k) if group == "strangers" else sat, "air": air, **base, **more}


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--moments", action="store_true")
    p.add_argument("--keep", type=pathlib.Path)
    p.add_argument("--check", action="store_true")
    p.add_argument("--rounds", type=int, default=1)
    p.add_argument("--paged", action="store_true")
    args = p.parse_args()
    group = {moment["n"]: name for name, moment in moments()}
    if args.moments:
        return json.dump({"skills": skills()[0], "moments": [moment for _, moment in moments()]}, sys.stdout, ensure_ascii=False)
    if args.keep:
        asked = [json.loads(row) for row in args.keep.read_text(encoding="utf-8").splitlines()]
        assert {row["n"] for row in asked} == set(group) and all(row["messages"][1]["content"].count(CODE) == 1 for row in asked), "a moment without the pick that was held"
        openings = [row["messages"][0]["content"] for row in asked]
        # Each skill's sentence is the same in all; only when this one last ran differs.
        KEPT.write_text(json.dumps({str(row["n"]): {"opening": opening, "told": row["messages"][1]["content"].split("\n")} for row, opening in zip(asked, openings)},
                                   ensure_ascii=False, indent=0) + "\n", encoding="utf-8")
        return None
    kept = {int(n): (one["opening"], "\n".join(one["told"])) for n, one in json.loads(KEPT.read_text(encoding="utf-8")).items()}
    ways = {"today": lambda opening, told: (opening, told), "why": lambda opening, told: (opening, told.replace(CODE, WHY))}
    if args.paged:
        gone = lambda told: re.sub(r"\n  - your act: skill stuffy-air[^\n]*", "", told)
        assert all(gone(told).count("stuffy-air") == 1 and len(LAST.findall(opening)) == 1 for opening, told in kept.values())
        ways = {"today": lambda opening, told: (opening, gone(told)), "why": lambda opening, told: (LAST.sub(r"Last wanted \1 ago and held back, as they were talking with each other.", opening), gone(told))}
    if args.check:
        for n in (1, 2, 3):
            print(f"--- {group[n]}\n" + "\n".join(line for line in kept[n][0].split("\n") if line.startswith("- stuffy-air")) + "\n" + "\n".join(line for line in ways["why"](*kept[n])[0].split("\n") if line.startswith("- stuffy-air")) + "\n" + ways["why"](*kept[n])[1])
        return None
    _, model, base = next(line.split()[:3] for line in (LAMP / "models").read_text().splitlines() if line.startswith("pai-thought "))
    model, base = os.environ.get("MODEL", model), os.environ.get("URL", base)
    secret, failed, sums = os.environ.get("KEY") or os.environ.get("LAMP_SENSOR_RELAY_KEY"), 0, collections.Counter()
    if not secret:
        sys.exit("ended before the first call: neither KEY nor LAMP_SENSOR_RELAY_KEY is set")
    for one in range(args.rounds):
        for n, (opening, told) in sorted(kept.items()):
            for way, put in ways.items():
                system, moment = put(opening, told)
                body = {"model": model, "stream": False, "reasoning_effort": "low",
                        "messages": [{"role": "system", "content": system}, {"role": "user", "content": moment}]}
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
                again = re.match(r"\W*([\w-]*)", said)[1] == "stuffy-air"
                sums[way, group[n]] += again
                sums[way, group[n], "of"] += 1
                print(f"{'again' if again else 'none '} {one + 1}.{n} {way} · {group[n]} · {said[:140]!r}", flush=True)
    print("\npicked again:")
    for way in ways:
        print(f"{way}: " + " · ".join(f"{name} {sums[way, name]} of {sums[way, name, 'of']}" for name in GROUPS))
    return None


if __name__ == "__main__":
    main()
