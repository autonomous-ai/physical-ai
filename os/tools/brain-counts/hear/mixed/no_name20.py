#!/usr/bin/env python3
"""no-name20: twenty questions to the lamp without its name. For a real lamp.

    no_name20.py make OUT              the sounds and OUT/no-name20.json, in the form of over-talk20 (one sound a case, all by one loudspeaker). macOS, `say` into files; nothing is played
    no_name20.py read RUN              a play's folder with `cases.jsonl` and `bus.jsonl` or `.gz`: from the last sound of the asking, as the player had it, to the lamp's first sound
    no_name20.py pair WITHOUT WITH     the same list on two builds of one evening: the bars
    no_name20.py --test

Whoever leaves the name out waits longest: 3.8 s in the middle and over 4 s in 11 of 30 in the night of 30 December (among.py). Hear 2's mend begins the better reading as a line seems to be for the lamp (#13331, 8249939264); it goes
only for lines without the name, and no list had any. Ten in a quiet room, and the same ten 1.5 s behind two others who have just talked, 10 dB softer at the lamp. Five voices, each twice in either half.
Nobody stands in front of the lamp: it has the words alone to go by, so some may get no answer on either build. That is counted, and is no fault of the mend.
BARS, before any play (31 Dec 2026, 16:40), the build with the mend against the one without, each list once and one after the other:
  answered: no more than 1 of 20 fewer · of those answered on both, at least 8: the middle of what each waits less is 0.3 s or more · over 4 s: no more than without · answers to a line of the others': no more than without."""
import json
import os
import re
import statistics
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path[:0] = [HERE, os.path.join(HERE, "..", "..", "slow_answers")]
import as_played as P  # noqa: E402

# Each wants words for an answer, as the first sound is what's measured, and none leaves anything behind that sounds into the next: no music, no timer.
ASKS = ("What time is it, please?", "Can you hear me?", "What can you see from there?", "Tell me a joke, please.", "What colour is your light right now?",
        "How warm is it in here?", "Can you tell me what day it is?", "Will it rain tomorrow?", "How bright is your light?", "What do you like to look at?")
BEFORE_S, GAP_S, SLOW_MS, LESS_MS, BOTH = 1, 1.5, 4_000, 300, 8
P.CALL = re.compile("|".join(re.escape(ask) for ask in ASKS))


def make(out):
    import numpy as np
    import over_talk as o
    c, rows = o.c, []
    os.makedirs(out, exist_ok=True)
    with tempfile.TemporaryDirectory() as folder:
        for i in range(20):
            ask, behind = ASKS[i % 10], i >= 10
            who = o.CALLERS[(i % 10 + behind) % 5]
            others = [voice for voice in o.CALLERS if voice != who]
            sound, lines = np.zeros(int(BEFORE_S * c.RATE)), []
            for k in range(4 * behind):
                voice, words = others[(i + 2 * (k % 2)) % 4], o.TALK[i % 5][k]
                one = o.spoken(voice, words, folder)
                one = one * 10 ** ((c.LEVEL - 10 - c.level(one)) / 20)
                lines.append({"from": round(len(sound) / 16), "to": round((len(sound) + len(one)) / 16), "voice": voice, "words": words, "role": "others"})
                sound = np.concatenate([sound, one, np.zeros(1600)])
            if behind:
                sound = np.concatenate([sound, np.zeros(int(GAP_S * c.RATE) - 1600)])
            call = o.spoken(who, ask, folder)
            call = call * 10 ** ((c.LEVEL - c.level(call)) / 20)
            lines.append({"from": round(len(sound) / 16) + 100, "to": round((len(sound) + len(call)) / 16) - 50, "voice": who, "words": ask, "role": "person"})
            name = f"no-name-{i + 1:02d}"
            c.put(f"{out}/{name}.wav", np.concatenate([sound, call]))
            rows.append({"id": name, "row": "It answers without a wait", "kind": "without its name, " + ("1.5 s behind two who talked" if behind else "in a quiet room"), "want": "answered or done; of the others nothing", "voice": who,
                         "wav": os.path.abspath(f"{out}/{name}.wav"), "say": [], "begin": 14, "quiet": 2, "max": 60, "rest": True, "lines": lines})
    with open(f"{out}/no-name20.json", "w") as file:
        json.dump(rows, file, indent=1)
    print(len(rows), "cases,", round(sum(row["lines"][-1]["to"] for row in rows) / 60_000, 1), "min of sound")


def half(one):
    return "behind others" if int(one["id"][-2:]) > 10 else "in quiet"


def report(asked, others):
    out = ["| | answered | middle, s | over 4 s |", "|---|---:|---:|---:|"]
    for name in ("in quiet", "behind others", None):
        some = [one for one in asked if name in (None, half(one))]
        waits = [one["all"] for one in some if one["all"] is not None]
        out.append(f"| {name or 'all'} | {len(waits)} of {len(some)} | {statistics.median(waits) / 1000 if waits else 0:.1f} | {sum(ms > SLOW_MS for ms in waits)} |")
    return [*out, f"answers to a line of the others': {others}"]


def pair(without, with_it):
    (was, was_others), (now, now_others) = without, with_it
    waits = [{one["id"]: one["all"] for one in some if one["all"] is not None} for some in (was, now)]
    both = sorted(set(waits[0]) & set(waits[1]))
    less = statistics.median([waits[0][name] - waits[1][name] for name in both] or [0])
    slow = [sum(ms > SLOW_MS for ms in some.values()) for some in waits]
    out = [f"answered {len(waits[0])} → {len(waits[1])} · on both {len(both)}, each waits less by {less / 1000:.2f} s in the middle · over 4 s {slow[0]} → {slow[1]} · to the others {was_others} → {now_others}"]
    if len(was) != 20 or len(now) != 20 or len(both) < BOTH:
        return [*out, "no verdict: not the twenty, or fewer than eight answered on both"]
    held = len(waits[1]) >= len(waits[0]) - 1 and less >= LESS_MS and slow[1] <= slow[0] and now_others <= was_others
    return [*out, "HELD" if held else "MISSED"]


def test():
    import over_talk as o
    assert len(set(ASKS)) == 10 and not any(re.search(r"\blamp\b", ask, re.I) for ask in ASKS) and not any(P.CALL.search(line) for talk in o.TALK for line in talk)
    base = 1_798_000_000_000

    def play(late, lost=(), taken=0):
        bus, played = [], []
        for n in range(20):
            if n in lost and lost[n] == "not played":
                continue
            at, us, name, sound = base + n * 60_000, (n * 60_000 + 5_100) * 1000, f"l-{n}", base + n * 60_000 + 7_000 + late + 10 * n
            played.append({"id": f"no-name-{n + 1:02d}", "said": [{"from": at + 5_100, "to": at + 7_000, "voice": "A", "words": ASKS[n % 10]}, {"from": at + 500, "to": at + 3_000, "voice": "B", "words": "We moved the shelves."}]})
            if n in lost:
                continue
            tell = lambda when, topic, **body: bus.append({"t": topic, "at": when, "b": body})  # noqa: E731
            tell(sound - 1_200, "hearing/line", line=name, final=True, start_us=us, words=ASKS[n % 10], sound={"for_ms": 1_900})
            tell(sound - 900, "call/verdict", line=name, settled=True, called={"open": True, "why": "meant"}, at_us=us + (sound - 900 - at - 5_100) * 1000)
            tell(sound, "act/progress", id=f"s-{n}", status="started", kind="speech", what="say", cause=name, at_us=us + (sound - at - 5_100) * 1000, took_ms=100)
        with tempfile.TemporaryDirectory() as folder:
            for file, some in (("cases.jsonl", played), ("bus.jsonl", sorted(bus, key=lambda row: row["at"]))):
                with open(os.path.join(folder, file), "w") as to:
                    to.writelines(json.dumps(row) + "\n" for row in some)
            asked, others = P.questions(folder)
        return asked, others + taken
    today, better = play(3_800), play(3_200)
    assert "| all | 20 of 20 | 3.9 | 0 |" in report(*today), report(*today)
    assert pair(today, better)[-1] == "HELD" and "less by 0.60 s" in pair(today, better)[0], pair(today, better)
    assert pair(today, play(3_600))[-1] == "MISSED" and pair(today, play(3_200, taken=1))[-1] == "MISSED"
    assert pair(today, play(3_200, lost={0: "", 1: ""}))[-1] == "MISSED" and pair(today, play(3_200, lost={0: ""}))[-1] == "HELD"
    assert pair(today, play(3_200, lost={0: "not played"}))[-1].startswith("no verdict") and pair(today, play(3_200, lost=dict.fromkeys(range(13), "")))[-1].startswith("no verdict")
    print("ok")


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        test()
    elif sys.argv[1:2] == ["make"] and len(sys.argv) == 3:
        make(sys.argv[2])
    elif sys.argv[1:2] == ["read"] and len(sys.argv) == 3:
        print("\n".join(report(*P.questions(sys.argv[2]))))
    elif sys.argv[1:2] == ["pair"] and len(sys.argv) == 4:
        print("\n".join(pair(P.questions(sys.argv[2]), P.questions(sys.argv[3]))))
    else:
        sys.exit(__doc__)
