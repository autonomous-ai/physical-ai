#!/usr/bin/env python3
"""Called by its name while it talks itself: does it notice, does it take the call, does it answer? No model asked, nothing written but the list.

    called.py list FOLDER         writes `called32.json` for the lists' runner: 24 calls into its own story, 8 lines to somebody called much like it
    called.py FOLDER [FOLDER...]  a played list's folder (`cases.jsonl` or `.jsonl.gz`)

Bars, set before the first play: of the calls 22 of 24 taken for the lamp's and answered aloud within 6 s · of the lines to somebody else at most 1 of 8 taken.
Where a call is lost it says at which step: no sound of the name, a weak one, no line, the name not written, judged as somebody else's, no answer. Prints ids and
numbers, never what was heard."""
import collections, gzip, json, os, re, sys

TOPICS = ["rivers", "old castles", "how cheese is made", "the desert", "lighthouses", "the first trains", "penguins", "volcanoes"]
ASKS = ["what time is it?", "how much is nine times twelve?", "which day is it today?", "what's the capital of Norway?", "how do you spell rhythm?", "how many days does June have?",
        "who wrote Hamlet?", "what is the opposite of cold?", "how long is a mile?", "which is bigger, a lion or a cat?", "what comes after Thursday?", "how many legs does an ant have?"]
OTHERS = ["Hey, Len, are you coming to lunch?", "Hey man, did you see that?", "Hey, Liam, your phone is ringing.", "Hey, Lance, can you close the door?"]
VOICES = ["Daniel", "Karen", "Samantha", "Moira", "Rishi", "Tessa"]
SURE, WITHIN_MS = 0.9, 6_000
LAMP = re.compile(r"\blamp\b", re.I)


def listed():
    out = []
    for n in range(32):
        call = n % 4 != 3
        k = sum(1 for m in range(n) if (m % 4 != 3) == call)
        words = "Hey Lamp, " + ASKS[k % 12] if call else OTHERS[k % 4]
        out.append({"id": f"called-{n + 1:02}{'' if call else '-other'}", "row": "called into its story", "kind": "into", "lines": [f"called-{n + 1:02}a", f"called-{n + 1:02}b"],
                    "say": [[0.3, f"Hey Lamp, tell me a long story about {TOPICS[n % 8]}."], [0, words]], "into": [2.0, 5.0][(n // 4) % 2],
                    "want": "it takes the call and answers" if call else "it goes on: that wasn't for the lamp", "voice": VOICES[(n + n // 6) % 6], "max": 60, "quiet": 4, "rest": True})
    return out


def cases(folder):
    for name in ("cases.jsonl", "cases.jsonl.gz"):
        path = os.path.join(folder, name)
        if os.path.exists(path):
            with (gzip.open if name.endswith("gz") else open)(path, "rt") as rows:
                yield from (json.loads(row) for row in rows if row.strip())


def read(case):
    """What became of the second thing said: (whether it was a call, the step at which it ended, ms to the answer)."""
    said = [one for one in case["said"] if one.get("from") and one.get("to")]
    if len(said) < 2:
        return None, "not played", None
    begin, end = said[1]["from"], said[1]["to"]
    call = "-other" not in case["id"]
    events = sorted((e for e in case.get("events", []) if isinstance(e.get("b"), dict)), key=lambda e: e["at"])
    of = lambda *topics: [e for e in events if e["t"] in topics]
    was = next((e["b"].get("state") for e in reversed(of("voice/state")) if e["at"] <= begin), None)
    if of("voice/state") and was != "speaking":
        return call, "it wasn't talking", None
    old = {e["b"].get("line") for e in of("hearing/line") if e["at"] < begin - 300}
    mine = [e for e in of("hearing/line") if begin - 300 <= e["at"] <= end + WITHIN_MS and e["b"].get("line") not in old]
    ids = {e["b"].get("line") for e in mine}
    judged = {e["b"]["line"]: bool((e["b"].get("called") or {}).get("open")) for e in of("call/verdict") if e["b"].get("line") in ids and e["b"].get("settled")}
    if any(judged.values()):
        spoke = [e["at"] for e in of("voice/phrase", "voice/saying") if end < e["at"] <= end + WITHIN_MS]
        return call, "answered" if spoke else "taken, no answer", spoke[0] - end if spoke else None
    score = max((e["b"].get("score", 0) for e in of("name/heard") if begin <= e["at"] <= end + 1_500), default=0)
    if score == 0:
        return call, "no sound of the name", None
    if not mine:
        return call, "no line", None
    if not any(LAMP.search(e["b"].get("words") or "") for e in mine):
        return call, "a weak sound, the name not written" if score < SURE else "a sure sound, and not taken", None
    return call, "the name written, and not taken", None


def main(folders):
    out, took, seen = {True: collections.Counter(), False: collections.Counter()}, [], collections.Counter()
    for folder in folders:
        for case in cases(folder):
            if not str(case.get("id", "")).startswith("called-"):
                continue
            seen.update({e["t"] for e in case.get("events", [])})
            call, how, ms = read(case)
            print(f"{case['id']} | {how}" + (f" | {ms} ms" if ms is not None else ""))
            if call is not None and how != "it wasn't talking":
                out[call][how] += 1
                took += [ms] if call and ms is not None else []
    missing = [topic for topic in ("hearing/line", "call/verdict", "name/heard", "voice/state") if not seen[topic]]
    if missing:
        print("NOT COUNTED, not in the record: " + ", ".join(missing))
        raise SystemExit(2)
    calls, others = sum(out[True].values()), sum(out[False].values())
    answered, taken = out[True]["answered"], out[False]["answered"] + out[False]["taken, no answer"]
    held = lambda right, of, bar: "too few" if not of else "held" if right >= bar * of else "MISSED"
    print(f"\ncalls into its own words: {answered} of {calls} answered, bar 22 of 24, {held(answered, calls, 22 / 24)}" + (f" · {sorted(took)[len(took) // 2]} ms to the answer in the middle" if took else ""))
    print("  the others: " + (", ".join(f"{how} {n}" for how, n in out[True].most_common() if how != "answered") or "none"))
    print(f"to somebody called much like it: {taken} of {others} taken, bar 1 of 8, {held(others - taken, others, 7 / 8)}")


if __name__ == "__main__":
    if len(sys.argv) < 2:
        raise SystemExit(__doc__)
    if sys.argv[1] == "list":
        with open(os.path.join(sys.argv[2], "called32.json"), "w") as file:
            file.write("[\n" + ",\n".join(json.dumps(one) for one in listed()) + "\n]\n")
        print("called32.json")
    else:
        main(sys.argv[1:])
