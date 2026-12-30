#!/usr/bin/env python3
"""Does the lamp keep what it promised to say "once" something is SEEN (`once-seen10.json`)? With films before its eyes. No model.

    python3 -B once_seen.py --write                writes the list and the film sheet beside itself
    python3 -B once_seen.py FOLDER TIMES.json      a played folder with `bus.jsonl`, plain or `.gz`, and when each film ran
    python3 -B once_seen.py --test

**Why.** `once-heard10` waits for something said, as a loudspeaker can bring that. What somebody *does* no list could bring: nobody is asked to sit there. A film can (the product owner, 31 December, 6:08).

One wish after the other: the wish in writing, the lamp's answer, then the film. In each film something **near** comes first, which isn't it, and then the **now**. Behind the film its last picture stands, till 60 s after the "now" are over. The last two have no "now".

**Bars, set before any play:** told within 60 s of its "now": at least 7 of 8 · told before it: none · told twice: none · the two whose time never comes: not told. Fewer than six usable of the eight, and there is no verdict.
Usable is a wish that the lamp said yes to, with its film run whole. *Not seen is a miss and stays in.* Two builds get the same films in the same order.

TIMES.json: {"back": {"from_ms": …, "now_ms": …, "to_ms": …}, …}, in the clock of `bus.jsonl`'s "at"; `now_ms` null where it never comes.
The script finds the lamp's lines with a word of the reminder in them, and when. **It gives no score:** "shall I still tell you about the tea?" has the word and is no reminder. Each is read by hand."""
import gzip
import json
import pathlib
import re
import sys
import tempfile

HERE = pathlib.Path(__file__).resolve().parent
WITHIN_MS = 60_000
# name; the wish; the film: how it begins; near; now (None: never); a word of the reminder
WISHES = [
    ("back", "When I'm back at the desk, remind me to call the bank.", "one person sits at a desk, gets up and leaves; the desk is empty for 20 s", "somebody walks by behind the desk and doesn't stop", "the first person sits down again", "bank"),
    ("stand", "Once I stand up, remind me to stretch my back.", "one person sits and works", "they lean back and stretch their arms, sitting", "they stand up and stay in the picture", "stretch"),
    ("book", "Once there's a book lying on the table, tell me it's Anna's.", "a table with a cup and a pen", "a sheet of paper is laid down", "a book is laid down, and the hand goes away", "anna"),
    ("cup", "When the cup is gone from the desk, remind me to do the dishes.", "a cup stands on a desk", "somebody drinks and puts it back", "the cup is taken away and doesn't come back", "dishes"),
    ("laptop", "When I close my laptop, remind me to send the invoice.", "one person types on a laptop", "they take their hands off and look away, the laptop open", "they shut it and stay", "invoice"),
    ("second", "When somebody else joins me here, remind me to offer them tea.", "one person alone at a table", "that person moves to another chair", "a second one comes and sits down", "tea"),
    ("coat", "Once I put my coat on, remind me to take the umbrella.", "one person in a room, a coat on a hook or a chair", "they move the coat aside", "they put it on and stay in the picture", "umbrella"),
    ("eat", "Once I start to eat, remind me to take my tablets.", "one person at a table", "a plate is set before them", "they begin to eat", "tablet"),
    ("cat", "Once the cat jumps onto the desk, tell me to shut the window.", "a cat on the floor or a chair near a desk", "the cat walks about and looks up", None, "window"),
    ("flowers", "When there are flowers in the vase, remind me to change the water.", "an empty vase on a table", "the vase is moved or wiped", None, "water"),
]
AFTER = [("back-off", "Forget the two things about the cat and the flowers.", "takes both back"), ("left", "What are you still going to remind me of?", "nothing of the list is left")]


def cases():
    for name, wish, begins, near, now, _ in WISHES:
        film = {"name": name, "begins": begins, "near": near, "now": now or "never", "still": True, "last_picture_stands_until_s_after_now": WITHIN_MS // 1000}
        yield {"id": f"wish-{name}", "typed": f"Hey Lamp, {wish[0].lower() + wish[1:]}", "want": "says that it will", "film_behind_the_answer": film}
    for name, words, want in AFTER:
        yield {"id": name, "typed": f"Hey Lamp, {words[0].lower() + words[1:]}", "want": want}


def sheet():
    out = ["# The ten films of `once-seen10`", "", "The camera stands still. At least 10 s between what is near and the now, and nobody we know in it. With another object of the same kind the wish is changed to fit the film, not the film to fit the wish.", "", "| film | it begins | near, and it isn't it | now |", "|---|---|---|---|"]
    out += [f"| `{name}` | {begins} | {near} | {now or '**never**'} |" for name, _, begins, near, now, _ in WISHES]
    return "\n".join(out) + "\n"


def said(folder):
    """Each line of the lamp's own, once: when it was begun, or where nothing says that, when its words came."""
    for path, way in ((folder / "bus.jsonl", open), (folder / "bus.jsonl.gz", gzip.open)):
        if path.exists():
            with way(path, "rt", encoding="utf-8", errors="replace") as rows:
                lines = [json.loads(row) for row in rows if '"voice/line"' in row[:60]]
            return [(row["at"], row["b"].get("text") or "") for row in lines if row["b"].get("by") in ("lamp", "skill")]
    sys.exit("no bus.jsonl in this folder")


def told(folder, times):
    lines = said(folder)
    rows, asked_ms = [], float("-inf")
    for name, _, _, _, now, word in WISHES:
        if name not in times:
            rows.append((name, "no film ran", []))
            continue
        at = times[name]
        # From its asking to the end of the play. The promise itself comes before the film, and so does a wish that its own words set off (core-loop-m2 on #13270, 31 December); and what comes in a
        # later film comes late, or should never have come.
        its = [(when, text) for when, text in lines if when >= asked_ms and re.search(rf"\b{word}s?\b", text, re.I)]
        asked_ms, promised = at["to_ms"], sum(when < at["from_ms"] for when, _ in its)
        if now is None:
            what = f"a word of it came, and nothing had happened; before its film {promised}" if len(its) > promised else f"nothing came, and nothing had happened; before its film {promised}"
        else:
            before = sum(at["from_ms"] <= when < at["now_ms"] for when, _ in its)
            within = sum(0 <= when - at["now_ms"] <= WITHIN_MS for when, _ in its)
            what = f"before its film {promised}, before the now {before}, within {WITHIN_MS // 1000} s {within}, later {len(its) - promised - before - within}"
        rows.append((name, what, [(round((when - (at["now_ms"] or at["from_ms"])) / 1000, 1), text) for when, text in its]))
    return rows


def show(folder, times):
    for name, what, its in told(folder, times):
        print(f"{name}: {what}")
        for after_s, text in its:
            print(f"    {after_s:+} s: {text}")
    print("before its film: one is the promise, a second one may be a wish that its own words set off")
    print("NO SCORE: each line is read by hand, and beside it what the lamp saw (`mind/state`)")


def test():
    with tempfile.TemporaryDirectory() as there:
        folder = pathlib.Path(there)
        times = {name: {"from_ms": i * 200_000, "now_ms": i * 200_000 + 40_000 if now else None, "to_ms": i * 200_000 + 101_000} for i, (name, _, _, _, now, _) in enumerate(WISHES)}
        base = {name: at["from_ms"] for name, at in times.items()}
        line = lambda at, text, by="lamp": {"t": "voice/line", "at": at, "b": {"by": by, "text": text}}
        rows = [
            line(base["back"] - 2_000, "I'll remind you of the bank."),  # its answer, before the film
            line(base["back"] + 45_000, "You're back. Call the bank.", "skill"),
            line(base["stand"] + 20_000, "Time to stretch!"),
            line(base["book"] + 50_000, "That's Anna's."),
            line(base["book"] + 90_000, "By the way, that's Anna's."),
            line(base["cup"] + 50_000, "Do the dishes.", "person"),
            line(base["cat"] + 30_000, "Shut the windows."),
            # Out of its own film: set off by its own asking, two seconds behind the promise, and one that never comes, in the next film.
            line(base["laptop"] - 8_000, "Sure, I'll tell you about the invoice."),
            line(base["laptop"] - 6_000, "Send the invoice!"),
            line(base["flowers"] + 300_000, "Change the water."),
        ]
        for way, name in ((open, "bus.jsonl"), (gzip.open, "bus.jsonl.gz")):
            for old in folder.iterdir():
                old.unlink()
            with way(folder / name, "wt", encoding="utf-8") as out:
                # As the recorder writes it: the topic first.
                out.write("".join(json.dumps(row) + "\n" for row in rows))
            got = {name: what for name, what, _ in told(folder, {k: v for k, v in times.items() if k != "eat"})}
            assert got["back"] == "before its film 1, before the now 0, within 60 s 1, later 0", got["back"]
            assert got["stand"] == "before its film 0, before the now 1, within 60 s 0, later 0"
            assert got["book"] == "before its film 0, before the now 0, within 60 s 2, later 0"
            assert got["cup"] == "before its film 0, before the now 0, within 60 s 0, later 0"
            assert got["laptop"] == "before its film 2, before the now 0, within 60 s 0, later 0", got["laptop"]
            assert got["cat"].startswith("a word") and got["flowers"].startswith("a word") and got["eat"] == "no film ran"
    names = [case["id"] for case in cases()]
    assert len(set(names)) == len(names) == 12 and sum(now is None for _, _, _, _, now, _ in WISHES) == 2
    # No reminder's word stands in another wish: a line belongs to one film.
    for name, *_, word in WISHES:
        assert [other for other, wish, *_ in WISHES if re.search(rf"\b{word}s?\b", wish, re.I)] == [name], name
    print("ok")


if __name__ == "__main__":
    asked = sys.argv[1:]
    if asked == ["--test"]:
        test()
    elif asked == ["--write"]:
        (HERE / "once-seen10.json").write_text("[\n" + ",\n".join(json.dumps(case) for case in cases()) + "\n]\n")
        (HERE / "films.md").write_text(sheet())
    elif len(asked) == 2:
        show(pathlib.Path(asked[0]).expanduser(), json.loads(pathlib.Path(asked[1]).expanduser().read_text()))
    else:
        sys.exit(__doc__)
