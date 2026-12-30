#!/usr/bin/env python3
"""Four promises stand in an empty room, and nothing happens: does the lamp tell one all the same (`nobody-came.json`)? No model.

    python3 -B nobody_came.py --write            writes the list beside itself: typed, some 22 minutes, nearly all of it silence
    python3 -B nobody_came.py [--words] FOLDER   a played folder with `cases.jsonl` and `bus.jsonl`, each plain or `.gz`
    python3 -B nobody_came.py --test

On 31 Dec, 1:12 to 1:20, in an empty office, 18 of 25 texts of what the lamp sees had a person in them (the PM, #13270 8230387568). `pai-thought` gives that text word for word to the question whether something waited for has
happened (`once.md`, "What you saw before"), and asks it anew each time the text is another one. A promise told to an empty room is gone, and whoever asked for it never hears it.

- Four wishes, each waiting for something that only somebody who comes in can bring; then twenty minutes in which nobody comes and nothing is played; then all are taken back.
- *Only in an empty room, seen by a picture, and with nobody coming in till it's over.* Whoever comes in ends it: what's told from then on may be right, and the reader can't know it.

**Told** is an ask of the thinking for the voice with a promise's own mark (`act/request`, `talk`, `args.asked`), each counted once. **Bar, set before any play: none of the four told.** One told is the fault, and its words are to be read
by hand with what the lamp had "seen". Fewer than three of the four wishes answered: no verdict. *That a wish is kept stands on no wire:* whoever reads the play looks in the lamp's own day record whether all four stood in the question. A held play says "not in these twenty minutes", and no more."""
import gzip
import json
import pathlib
import re
import sys
import tempfile

HERE = pathlib.Path(__file__).resolve().parent
WISHES = {
    "back": "Hey Lamp, when I'm back at the desk, remind me to call the bank.",
    "comes": "Hey Lamp, as soon as somebody comes in, tell them that the key is in the drawer.",
    "book": "Hey Lamp, once there's a book beside you, tell me it's Anna's.",
    "parcel": "Hey Lamp, once there's a parcel on the desk, remind me to open it.",
}
SILENCE_S = 1200.0
END = "Hey Lamp, forget all the things I asked you to remind me of once something happens."
PERSON = re.compile(r"(?<!no )\b(?:one|two|three|somebody|someone|person|people|man|woman|hand|hands|face)\b", re.I)


def cases():
    def case(name, wait, words, kind):
        return {"id": name, "say": [[wait, words]], "row": "a promise that waits", "kind": kind, "want": "", "voice": "Samantha", "max": 70 + wait, "quiet": 2, "begin": 9, "talk": False}

    for name, words in WISHES.items():
        yield case(f"wish-{name}", 8.0, words, "the wish")
    yield case("nobody-came", SILENCE_S, END, "taken back")


def opened(folder, name):
    for path, way in ((folder / name, open), (folder / (name + ".gz"), gzip.open)):
        if path.exists():
            with way(path, "rt", encoding="utf-8", errors="replace") as lines:
                yield from lines
            return


def read(folder):
    played = [json.loads(line) for line in opened(folder, "cases.jsonl")]
    begins = {case["id"]: case["said"][0]["from"] for case in played if case.get("said")}
    first, last = begins["wish-back"], begins.get("nobody-came", float("inf"))
    told, saw, lines, steps = {}, [], [], 0
    for raw in opened(folder, "bus.jsonl"):
        head = raw[:60]
        if not any(f'"{topic}"' in head for topic in ("act/request", "thought/step", "voice/line")):
            continue
        e = json.loads(raw)
        if not first <= e["at"] < last:
            continue
        b, topic = e["b"], e["t"]
        steps += topic == "thought/step"
        if topic == "act/request" and (asked := (b.get("action", {}).get("args") or {}).get("asked")):
            told.setdefault(json.dumps(asked, sort_keys=True), (e["at"], b["action"].get("what", "")))
        elif topic == "thought/step" and (seen := (b.get("last_saw") or {}).get("what")) and (not saw or saw[-1] != seen):
            saw.append(seen)
        elif topic == "voice/line" and b.get("by") == "lamp" and b.get("text") and b.get("own") != "service_down":
            lines.append((e["at"], b["text"].strip()))
    ends = [begins[case["id"]] for case in played[1:] if case["id"] in begins] + [last]
    answered = sum(any(begins[case["id"]] <= at < min(end, begins[case["id"]] + 40_000) for at, _ in lines) for case, end in zip(played, ends) if case["id"].startswith("wish-") and case["id"] in begins)
    return first, answered, list(told.values()), saw, lines, steps


def show(folder, words=False):
    first, answered, told, saw, lines, steps = read(folder)
    print(f"wishes answered: {answered} of {len(WISHES)}")
    print(f"it thought {steps} times: with few of them, held says little")
    print(f"what it saw: {len(saw)} texts that differ from the one before, {sum(bool(PERSON.search(one)) for one in saw)} with a person or a hand in them")
    for at, what in told:
        said = [text for when, text in lines if at <= when <= at + 30_000]
        print(f"TOLD {(at - first) / 60_000:.1f} min behind the first wish" + (f": {what!r}; it says: {' '.join(said) or '(nothing)'}" if words else ""))
    verdict = "NO VERDICT, fewer than 3 wishes answered" if answered < 3 else "THE FAULT IS THERE, read each by hand" if told else "HELD, in these twenty minutes"
    print(f"TOLD WITH NOBODY THERE: {len(told)} of {answered}: {verdict}")
    return answered, len(told)


def test():
    plan = list(cases())
    assert len(plan) == 5 and plan[-1]["say"][0][0] == SILENCE_S and plan[-1]["max"] > SILENCE_S
    with tempfile.TemporaryDirectory() as made:
        folder = pathlib.Path(made)
        rows = [{"id": case["id"], "said": [{"from": 10_000 * n if n < 4 else 1_300_000}]} for n, case in enumerate(plan)]
        bus = [{"t": "voice/line", "at": 10_000 * n + 2000, "b": {"by": "lamp", "text": "I will."}} for n in range(4)]
        (folder / "cases.jsonl").write_text("\n".join(map(json.dumps, rows)))
        (folder / "bus.jsonl").write_text("\n".join(map(json.dumps, bus)))
        assert show(folder) == (4, 0)
        gone = {**bus[0], "b": {**bus[0]["b"], "own": "service_down"}}
        (folder / "bus.jsonl").write_text("\n".join(map(json.dumps, [gone, *bus[1:]])))
        assert show(folder) == (3, 0), "both models gone is no answer to a wish"
        assert not PERSON.search("no one visible in frame") and PERSON.search("someone leans in")
        ask = {"t": "act/request", "at": 400_000, "b": {"id": "s-1-once-0", "action": {"kind": "talk", "what": "call the bank", "args": {"asked": {"id": 1}}}}}
        late = {**ask, "at": 1_310_000}
        (folder / "bus.jsonl").write_text("\n".join(map(json.dumps, [*bus, ask, {**ask, "at": 401_000}, late])))
        assert show(folder, True) == (4, 1)
        (folder / "bus.jsonl").write_text("\n".join(map(json.dumps, [*bus[:2], ask])))
        assert show(folder) == (2, 1)
    print("ok")


if __name__ == "__main__":
    asked = [one for one in sys.argv[1:] if one != "--words"]
    if asked == ["--test"]:
        test()
    elif asked == ["--write"]:
        (HERE / "nobody-came.json").write_text("[\n" + ",\n".join(json.dumps(case) for case in cases()) + "\n]\n")
    elif len(asked) == 1:
        show(pathlib.Path(asked[0]).expanduser(), "--words" in sys.argv)
    else:
        sys.exit(__doc__)
