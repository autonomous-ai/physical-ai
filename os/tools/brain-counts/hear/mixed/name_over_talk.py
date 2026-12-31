#!/usr/bin/env python3
"""name-over-talk10: "Hey Lamp" and nothing more, laid over two who go on talking for twenty seconds. For a real lamp.

    name_over_talk.py make OUT      the sounds and OUT/name-over-talk10.json, in the form of over-talk20 (one sound a case, all by one loudspeaker). macOS, `say` into files; nothing is played
    name_over_talk.py read RUN...   a play's folder with `cases.jsonl` and `bus.jsonl` or `.gz`: from the last sound of the call, as the player had it, to the lamp's first sound
    name_over_talk.py --test

On 31 December, 9:45, somebody called it so among others and was answered 29.5 s later: the line stayed open as the others went on, and nobody could tell that the caller had said it all (PM on #13331, 8243395965).
In over-talk20 every call goes on with a question, and strict_calls.py leaves a bare name out, so no list had this. Six "Hey Lamp", two "Hi Lamp", two "Hello Lamp", five voices; the two others begin 5 s before it, 10 dB softer at the lamp, and leave no gap over 0.3 s.
BARS, before any play (31 Dec 2026, 13:46), for a build with a mend: a first sound within 4 s of the call's end in 9 of 10, and no answer to a line of the others'. Today's build beside it, the same evening: does it answer 9 of 10 within 4 s as well, this list doesn't show the fault and proves no mend."""
import json
import os
import re
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path[:0] = [HERE, os.path.join(HERE, "..", "..", "slow_answers")]
import as_played as P  # noqa: E402

HELLOS = ("Hey", "Hey", "Hi", "Hey", "Hello", "Hey", "Hi", "Hey", "Hello", "Hey")
BEFORE_S, BEHIND_S, WITHIN_MS = 5, 20, 4_000
P.CALL = re.compile(r"\b(?:hey|hi|hello),? lamp\b", re.I)


def make(out):
    import numpy as np
    import over_talk as o
    c, rows = o.c, []
    os.makedirs(out, exist_ok=True)
    with tempfile.TemporaryDirectory() as folder:
        for i, hello in enumerate(HELLOS):
            who = o.CALLERS[i % 5]
            others = [voice for voice in o.CALLERS if voice != who]
            two, talk = (others[i % 4], others[(i + 2) % 4]), o.TALK[(i + i // 5) % 5]
            words = f"{hello} Lamp."
            call = o.spoken(who, words, folder)
            need, sound, lines, k = BEFORE_S * c.RATE + len(call) + BEHIND_S * c.RATE, np.zeros(0), [], i % 2
            while len(sound) < need:
                one = o.spoken(two[k % 2], talk[k % 8], folder)
                one = one * 10 ** ((c.LEVEL - 10 - c.level(one)) / 20)
                lines.append({"from": round(len(sound) / 16), "to": round((len(sound) + len(one)) / 16), "voice": two[k % 2], "words": talk[k % 8], "role": "others"})
                sound, k = np.concatenate([sound, one, np.zeros(1600)]), k + 1
            at = BEFORE_S * c.RATE
            sound[at:at + len(call)] += call * 10 ** ((c.LEVEL - c.level(call)) / 20)
            name = f"name-over-{i + 1:02d}"
            c.put(f"{out}/{name}.wav", sound)
            lines.append({"from": round(at / 16) + 100, "to": round((at + len(call)) / 16) - 50, "voice": who, "words": words, "role": "person"})
            lines.sort(key=lambda line: line["from"])
            rows.append({"id": name, "row": "It answers without a wait", "kind": f'"{hello} Lamp" and no more, over two who talk on', "want": "a first sound within 4 s of the call; of the others nothing", "voice": who,
                         "wav": os.path.abspath(f"{out}/{name}.wav"), "say": [], "begin": 14, "quiet": 2, "max": 60, "rest": True, "lines": lines})
    with open(f"{out}/name-over-talk10.json", "w") as file:
        json.dump(rows, file, indent=1)
    print(len(rows), "cases,", round(sum(max(line["to"] for line in row["lines"]) for row in rows) / 60_000, 1), "min of sound")


def report(asked, others):
    out = [f"  {one['id']}: " + (f"{one['all'] / 1000:.1f} s" if one["all"] is not None else "no answer") for one in asked]
    soon = sum(one["all"] is not None and one["all"] <= WITHIN_MS for one in asked)
    waits = sorted(one["all"] for one in asked if one["all"] is not None)
    middle = f"{waits[len(waits) // 2] / 1000:.1f} s" if waits else "none"
    out.append(f"within 4 s of the call: {soon} of {len(asked)}; answered {len(waits)}; the middle {middle}; answers to a line of the others': {others}")
    return [*out, "no verdict: not the ten" if len(asked) != 10 else "HELD" if soon >= 9 and not others else "MISSED"]


def read(folders):
    for folder in folders:
        asked, others = P.questions(folder)
        print(folder + "\n" + "\n".join(report(asked, others)))


def test():
    assert len(HELLOS) == 10 and [HELLOS.count(word) for word in ("Hey", "Hi", "Hello")] == [6, 2, 2]
    assert P.CALL.search("Hey Lamp.") and P.CALL.search("Hello, Lamp.") and not P.CALL.search("The lamp fell over.")
    base = 1_798_000_000_000
    rows, played = [], []
    for n in range(10):
        # The call ends at 6 s; the first is answered 2 s behind that, the others as `late` says.
        at, us, name = base + n * 60_000, (n * 60_000 + 5_100) * 1000, f"l-{n}"
        played.append({"id": f"name-over-{n + 1:02d}", "said": [{"from": at + 5_100, "to": at + 6_000, "voice": "A", "words": "Hey Lamp."}, {"from": at + 3_000, "to": at + 26_000, "voice": "B", "words": "We moved the shelves."}]})
        rows.append((n, at, us, name))

    def play(late, taken=0):
        bus = []
        for n, at, us, name in rows:
            sound = at + 6_000 + (late if n else 2_000)
            tell = lambda when, topic, **body: bus.append({"t": topic, "at": when, "b": body})
            tell(sound - 1_200, "hearing/line", line=name, final=True, start_us=us, words="Hey Lamp.", sound={"for_ms": (sound - 1_400) - (at + 5_100)})
            tell(sound - 900, "call/verdict", line=name, settled=True, called={"open": True, "why": "name"}, at_us=us + (sound - 900 - at - 5_100) * 1000)
            tell(sound, "act/progress", id=f"s-{n}", status="started", kind="speech", what="say", cause=name, at_us=us + (sound - at - 5_100) * 1000, took_ms=100)
        with tempfile.TemporaryDirectory() as folder:
            for file, some in (("cases.jsonl", played), ("bus.jsonl", sorted(bus, key=lambda row: row["at"]))):
                with open(os.path.join(folder, file), "w") as to:
                    to.writelines(json.dumps(row) + "\n" for row in some)
            asked, others = P.questions(folder)
        return report(asked, others + taken)
    assert play(3_000)[-1] == "HELD" and "within 4 s of the call: 10 of 10" in play(3_000)[-2], play(3_000)
    assert play(29_500)[-1] == "MISSED" and "within 4 s of the call: 1 of 10; answered 10; the middle 29.5 s" in play(29_500)[-2], play(29_500)
    assert play(3_000, taken=1)[-1] == "MISSED" and report([], 0)[-1].startswith("no verdict")
    print("ok")


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        test()
    elif sys.argv[1:2] == ["make"] and len(sys.argv) == 3:
        make(sys.argv[2])
    elif sys.argv[1:2] == ["read"] and len(sys.argv) > 2:
        read(sys.argv[2:])
    else:
        sys.exit(__doc__)
