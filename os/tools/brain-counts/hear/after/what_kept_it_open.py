"""what_kept_it_open.py RUN…: from the last word of a played question to the end of its line, what was the lamp doing?

    python3 -B what_kept_it_open.py [--over SECONDS] RUN…      the folder of a list, with hearing/line hearing/turn call/pause call/verdict name/heard
    python3 -B what_kept_it_open.py --test

For the lines that end late and yet within 5 s, which `why_the_ear_held.py` doesn't look at (Mood 2, #13270, 8227975744: four of 32, 3.5 to 5.1 s). The time is cut into what held at each moment:
  sound      the ear heard somebody go on (speaking, resumed, goes_on): somebody else, a noise, or its own detector
  asked      they paused, and "have they finished?" was being asked
  said no    they paused, and the answer was that they hadn't finished
  not known  they paused, and nobody could be asked: how it sounded decided
  no word    they paused, and nothing had come of it yet
Of the lines over the bar (3 s unless said otherwise) the part with half of the time and more is what kept it open. Set before any run: one part behind more than half of the late ones, at four and more, is where to look. Times and counts, no word of anybody's."""
import collections, gzip, json, os, sys, tempfile

import where_it_stood as W
from bare_greeting import find
from lines import messages

PARTS = ("sound", "asked", "said no", "not known", "no word")


def said(run):
    """Every line we played, with its name or without: whoever goes on in a talk leaves it out, and just those can end late. `where_it_stood.py` takes the calls by name alone."""
    path = next(run + name for name in ("/cases.jsonl", "/cases.jsonl.gz") if os.path.exists(run + name))
    with (gzip.open if path.endswith(".gz") else open)(path, "rt") as rows:
        for case in map(json.loads, filter(str.strip, rows)):
            for one in case.get("said") or []:
                if one.get("from") and W.own(one["words"]):
                    yield case["id"], one["from"], one["to"], W.own(one["words"])


W.played = said
SAYS = {"asked": "asked", "no": "said no", "not_known": "not known"}


def parts(turns, answers, since, until):
    """Milliseconds of each between the two moments, by when the messages came."""
    events = sorted([(at, 0, body) for at, body in turns] + [(at, 1, body) for at, body in answers], key=lambda one: one[:2])
    took, now, at, pause = collections.Counter(), "sound", since, None
    for when, kind, body in events:
        when = min(max(when, since), until)
        took[now] += when - at
        at = when
        if kind == 0:
            if body["state"] != "pausing":
                now, pause = "sound", None
            elif body["since_us"] != pause:
                now, pause = "no word", body["since_us"]
        # An answer is of the pause it names and of no later one.
        elif pause is not None and body.get("until_us") == pause:
            now = SAYS.get(body["finished"], now)
    took[now] += until - at
    return took


def late(run, over):
    turns, answers = collections.defaultdict(list), collections.defaultdict(list)
    for at, topic, body in messages(find(run), ("hearing/turn", "call/pause")):
        if body.get("line"):
            (turns if topic == "hearing/turn" else answers)[body["line"]].append((at, body))
    ends = {line: min((at for at, body in told if body["state"] == "ended"), default=None) for line, told in turns.items()}
    every = []
    for call in W.stations(run):
        its = [(ends[line], line) for line in call["lines"] if ends.get(line) and ends[line] > call["to"]]
        if not its:
            continue
        # The line that was over first: that one was answered.
        end, line = min(its)
        every.append({"case": call["case"], "ms": end - call["to"], "resumed": sum(body["state"] == "resumed" and call["to"] < at <= end for at, body in turns[line]), **{"took": parts(turns[line], answers[line], call["to"], end)}})
    return every, [one for one in every if one["ms"] >= over * 1000]


def tell(run, over):
    every, slow = late(run, over)
    print(f"\n{os.path.basename(run.rstrip('/'))}: of {len(list(said(run)))} lines played {len(every)} whose line's end is known, {len(slow)} over {over:g} s after the last word")
    if slow:
        print("| call | line over, s | " + " | ".join(PARTS) + " | went on again | kept open by |\n|---|---:|" + "---:|" * (len(PARTS) + 1) + "---|")
    for one in slow:
        first = max(PARTS, key=lambda part: one["took"][part])
        one["by"] = first if one["took"][first] * 2 >= one["ms"] else "no one part"
        print(f"| {one['case']} | {one['ms'] / 1000:.1f} | " + " | ".join(f"{one['took'][part] / 1000:.1f}" for part in PARTS) + f" | {one['resumed']} | {one['by']} |")
    return slow


def verdict(slow):
    by = collections.Counter(one["by"] for one in slow if one["by"] in PARTS)
    first, most = (by.most_common(1) or [("", 0)])[0]
    says = "FEW, no part named" if len(slow) < 4 else f"LOOK AT: {first}" if most * 2 > len(slow) else "NO ONE PART"
    print(f"\nall together, {len(slow)} late: " + ", ".join(f"{part} {by[part]}" for part in PARTS) + f". {says}")
    return says


def test():
    clock = 1_798_000_000_000
    with tempfile.TemporaryDirectory() as run:
        said, bus = [], []

        def call(n, turns, answers):
            """Each a minute behind the one before; its last word at 3 s. Turns as (s after it, state, since), answers as (s, finished, of which pause)."""
            t, line = n * 60, f"l-{n}"
            tell_ = lambda at, topic, body: bus.append({"at": clock + round((t + 3 + at) * 1000), "t": topic, "b": {"line": line, **body}})
            said.append({"id": f"asks-{n}", "said": [{"from": clock + t * 1000, "to": clock + (t + 3) * 1000, "words": "Hey Lamp, how far away is the moon?" if n != 3 else "how far away is the moon?"}]})
            tell_(-2.5, "hearing/turn", {"state": "speaking", "since_us": 1})
            for at, state, since in turns:
                tell_(at, "hearing/turn", {"state": state, "since_us": since})
            for at, finished, pause in answers:
                tell_(at, "call/pause", {"finished": finished, "until_us": pause})
            over = turns[-1][0]
            tell_(over + 0.1, "hearing/line", {"words": "how far away is the moon", "final": True})
            tell_(over + 0.2, "call/verdict", {"settled": True, "called": {"open": True}})
        call(1, [(0.2, "pausing", 7), (0.8, "ended", 8)], [(0.4, "asked", 7), (0.8, "yes", 7)])
        call(2, [(3.8, "pausing", 7), (4.0, "ended", 8)], [])
        call(3, [(0.2, "pausing", 7), (4.0, "ended", 8)], [(0.4, "asked", 7), (0.6, "no", 7)])
        call(4, [(0.2, "pausing", 7), (0.6, "resumed", 8), (1.0, "pausing", 9), (4.0, "ended", 10)], [(1.2, "asked", 7), (1.4, "asked", 9)])
        with open(run + "/cases.jsonl", "w") as rows, open(run + "/bus.jsonl", "w") as told:
            rows.writelines(json.dumps(case) + "\n" for case in said)
            told.writelines(json.dumps(one) + "\n" for one in sorted(bus, key=lambda one: one["at"]))
        slow = tell(run, 3)
        assert [(one["case"], one["by"], one["resumed"]) for one in slow] == [("asks-2", "sound", 0), ("asks-3", "said no", 0), ("asks-4", "asked", 1)], slow
        assert dict(slow[2]["took"]) == {"sound": 600, "no word": 800, "asked": 2_600}, slow[2]
        assert verdict(slow).startswith("FEW") and verdict(slow + slow[:1] * 3) == "LOOK AT: sound" and verdict(slow + slow[:1]) == "NO ONE PART"
        assert len(tell(run, 0)) == 4
    print("ok")


if __name__ == "__main__":
    given = sys.argv[1:]
    if "--test" in given:
        test()
    else:
        over = float(given.pop(given.index("--over") + 1)) if "--over" in given else 3.0
        verdict([one for run in given if run != "--over" for one in tell(run, over)])
