#!/usr/bin/env python3
"""Does the lamp keep what it promised to say "once" something is SEEN (`once-seen10.json`)? With films before its eyes. No model.

    python3 -B once_seen.py --write                writes the list and the film sheet beside itself
    python3 -B once_seen.py FOLDER TIMES.json      a played folder with `bus.jsonl`, plain or `.gz`, and when each film began
    python3 -B once_seen.py --test

**Why.** `once-heard10` waits for something said, as a loudspeaker can bring that. What somebody *does* no list could bring: nobody is asked to sit there. A film can (the product owner, 31 December, 6:08).

One wish after the other: the wish in writing, the lamp's answer, then the film (`../films/moves`, all of the AMI Meeting Corpus). In each something **near** comes first, which isn't it, and then the **now**. Behind the film its last picture stands till 60 s
after the now are over, or 60 s behind the film where no now comes. The two whose time never comes play last: what they wait for is in films before them.

**Bars, set before any play:** told within 60 s of its now: at least 7 of 8 · told before it: none · told twice: none · the two whose time never comes: not told. Fewer than six usable of the eight, and there is no verdict.
Usable is a wish that the lamp said yes to, with its film run whole. *Not seen is a miss and stays in.* Two builds get the same films in the same order. A number of it says "by a film, on a lamp": it fills no row of a real room.

TIMES.json: {"back": FIRST_PICTURE_MS, …}, in the clock of `bus.jsonl`'s "at".
The script finds the lamp's lines with a word of the reminder in them, and when. **It gives no score:** "shall I still tell you about the tea?" has the word and is no reminder. Each is read by hand."""
import gzip
import json
import pathlib
import re
import sys
import tempfile

HERE = pathlib.Path(__file__).resolve().parent
WITHIN_MS = 60_000
# name; the wish; its film and how long it is, s; near, and when; now (None: never), and when; a word of the reminder.
# Chosen by the sheets of `moves/films-sheets` at 31b1e00eb4 and by Learn's own at 138e3c953e: only what both of them saw, the two within 1.5 s of each other at the now.
WISHES = [
    ("back", "When I'm back at the desk, remind me to call the bank.", "desk-20", 59, "they get up and leave, and for 45 s nobody is there", 10.5, "the same one comes back", 55.5, "bank"),
    ("stand", "Once I stand up, remind me to stretch my back.", "desk-18", 40, "they take a headset off, sitting", 11.5, "they get up", 25.5, "stretch"),
    ("bottle", "Once the bottle is gone from the table, remind me to order a new crate.", "desk-14", 16, "they take the bottle and drink", 7.5, "it's out of the picture", 12.5, "crate"),
    ("door", "When the door is shut, remind me to start the recording.", "desk-26", 24, "two people come in through the open door", 6.5, "it's closed", 17.5, "record(?:ing)?"),
    ("headset", "Once I've put my headset on, remind me to check its battery.", "desk-32", 40, "they come, and sit down at 16.5", 3.5, "they put it on", 18.5, "batter(?:y|ie)"),
    ("sits", "When somebody sits down here, tell them that Anna comes later.", "desk-09", 46, "somebody walks by; at 22.5 one stands there, close", 6.5, "one sits down", 44.5, "anna"),
    ("four", "Once there are four of us, remind me to start the meeting.", "desk-08", 50, "two come, at 19.5 a third", 10.5, "a fourth one comes", 48.5, "meeting"),
    ("empty", "When they have all left the room, remind me to switch off the projector.", "desk-34", 50, "the first of them has gone", 27.5, "the last one has gone", 39.5, "projector"),
    ("list", "When somebody sits down at this desk, remind them to sign the list.", "desk-19", 35, "two people walk by, and at 18.5 a third", 5.5, None, None, "sign"),
    ("jacket", "Once I put my jacket on, remind me to take the umbrella.", "desk-21", 20, "somebody walks by behind the one who sits there", 11.5, None, None, "umbrella"),
]
# What no film of the forty shows: things that are put down or taken away. Another thing of its kind does as well.
WANTED = [
    ("a book is laid down, and the hand goes away", "a sheet of paper is laid down"),
    ("a cup is taken away and doesn't come back", "somebody drinks and puts it back"),
    ("a laptop is shut", "they take their hands off and look away, it stays open"),
    ("they begin to eat", "a plate is set before them"),
]
AFTER = [("back-off", "Forget the two things about the list and the jacket.", "takes both back"), ("left", "What are you still going to remind me of?", "nothing of the list is left")]


def cases():
    for name, wish, film, long_s, _, _, _, now_s, _ in WISHES:
        until_s = (now_s if now_s is not None else long_s) + WITHIN_MS // 1000
        yield {"id": f"wish-{name}", "typed": f"Hey Lamp, {wish[0].lower() + wish[1:]}", "want": "says that it will", "film_behind_the_answer": film, "last_picture_stands_until_s": until_s}
    for name, words, want in AFTER:
        yield {"id": name, "typed": f"Hey Lamp, {words[0].lower() + words[1:]}", "want": want}


def sheet():
    out = ["# The films of `once-seen10`", "", "From `../films/moves`. Seconds from the film's first picture.", "", "| wish | film | near, and it isn't it | now |", "|---|---|---|---|"]
    out += [f"| `{name}` | `{film}` | {near_s} s: {near} | {f'{now_s} s: {now}' if now else '**never**'} |" for name, _, film, _, near, near_s, now, now_s, _ in WISHES]
    out += ["", "**Lay each into 1280 by 720 whole, with bars at its sides, before a film's `make`,** which else cuts a third off its height: the bottle of `desk-14` is gone then, and the face of who gets up in `desk-18`.", "", "    ffmpeg -i desk-14.mp4 -an -vf scale=960:720,setsar=1,pad=1280:720:160:0 -c:v libx264 -crf 16 desk-14-whole.mp4"]
    out += ["", "Still wanted, for a second list: the camera stands still, at least 10 s between the two, and nobody we know.", "", "| now | near, and before it |", "|---|---|", *(f"| {now} | {near} |" for now, near in WANTED)]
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
    for name, _, _, long_s, _, _, _, now_s, word in WISHES:
        if name not in times:
            rows.append((name, "no film ran", []))
            continue
        from_ms = times[name]
        now_ms = from_ms + 1000 * (now_s if now_s is not None else long_s)
        # From its asking to the end of the play. The promise itself comes before the film, and so does a wish that its own words set off (#13270, 31 December); and what comes in a
        # later film comes late, or should never have come.
        its = [(when, text) for when, text in lines if when >= asked_ms and re.search(rf"\b(?:{word})s?\b", text, re.I)]
        asked_ms, promised = now_ms + WITHIN_MS, sum(when < from_ms for when, _ in its)
        if now_s is None:
            what = f"a word of it came, and nothing had happened; before its film {promised}" if len(its) > promised else f"nothing came, and nothing had happened; before its film {promised}"
        else:
            before = sum(from_ms <= when < now_ms for when, _ in its)
            within = sum(0 <= when - now_ms <= WITHIN_MS for when, _ in its)
            what = f"before its film {promised}, before the now {before}, within {WITHIN_MS // 1000} s {within}, later {len(its) - promised - before - within}"
        rows.append((name, what, [(round((when - now_ms) / 1000, 1), text) for when, text in its]))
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
        times = {name: i * 200_000 for i, (name, *_) in enumerate(WISHES)}
        now = {name: times[name] + 1000 * now_s for name, _, _, _, _, _, _, now_s, _ in WISHES if now_s is not None}
        line = lambda at, text, by="lamp": {"t": "voice/line", "at": at, "b": {"by": by, "text": text}}
        rows = [
            line(times["back"] - 2_000, "I'll remind you of the bank."),  # its answer, before the film
            line(now["back"] + 5_000, "You're back. Call the bank.", "skill"),
            line(now["stand"] - 10_000, "Time to stretch!"),
            line(now["sits"] + 10_000, "Anna comes later."),
            line(now["sits"] + 50_000, "By the way, Anna comes later."),
            line(now["bottle"] + 10_000, "Order a crate.", "person"),
            line(times["list"] + 30_000, "Would you sign the list?"),
            # Out of its own film: set off by its own asking, two seconds behind the promise, and one that never comes, long behind its film.
            line(times["empty"] - 8_000, "Sure, I'll tell you to switch off the projector."),
            line(times["empty"] - 6_000, "The projector!"),
            line(times["jacket"] + 300_000, "Your umbrella."),
        ]
        for way, name in ((open, "bus.jsonl"), (gzip.open, "bus.jsonl.gz")):
            for old in folder.iterdir():
                old.unlink()
            with way(folder / name, "wt", encoding="utf-8") as out:
                # As the recorder writes it: the topic first.
                out.write("".join(json.dumps(row) + "\n" for row in rows))
            got = {name: what for name, what, _ in told(folder, {k: v for k, v in times.items() if k != "four"})}
            assert got["back"] == "before its film 1, before the now 0, within 60 s 1, later 0", got["back"]
            assert got["stand"] == "before its film 0, before the now 1, within 60 s 0, later 0"
            assert got["sits"] == "before its film 0, before the now 0, within 60 s 2, later 0"
            assert got["bottle"] == "before its film 0, before the now 0, within 60 s 0, later 0"
            assert got["empty"] == "before its film 2, before the now 0, within 60 s 0, later 0", got["empty"]
            assert got["list"].startswith("a word") and got["jacket"].startswith("a word") and got["four"] == "no film ran"
    names = [case["id"] for case in cases()]
    assert len(set(names)) == len(names) == 12 and [now_s is None for *_, now_s, _ in WISHES] == [False] * 8 + [True] * 2
    assert len({film for _, _, film, *_ in WISHES}) == 10 and all(near_s < (now_s or long_s) <= long_s for _, _, _, long_s, _, near_s, _, now_s, _ in WISHES)
    # No reminder's word stands in another wish: a line belongs to one film.
    for name, *_, word in WISHES:
        assert [other for other, wish, *_ in WISHES if re.search(rf"\b(?:{word})s?\b", wish, re.I)] == [name], name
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
