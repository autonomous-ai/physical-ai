#!/usr/bin/env python3
"""The exam's third sitting: the same memory, and beside the talk everything that stood in the lamp's list of what happened. A test alone: nothing of it is in the lamp.

    python3 -B all_that_was.py table ENTRIES EVENTS WHOSE TABLE        # every thing once, in words, with its time; asks nobody
    python3 -B all_that_was.py vectors TABLE FOUND VECTORS PROGRAM     # each text's meaning, by the memory's own model (`exam_embed`, four at once)
    python3 -B all_that_was.py lay TABLE FOUND TIMES VECTORS OUT [PROOFS...]       # asks nobody; then: answer.py OUT FOLDER
    python3 -B all_that_was.py --test

ENTRIES is `entries.py`'s, EVENTS what `sit.py` was fed with, TIMES `at_that_time.py`'s. Each question gets at most 200 things in place of what the memory had found: of the stretch it
asks about first, and, past `WITHIN` of them or with no time named, by three orders joined as the memory joins its own (each gives 1 / (60 + place)): the words it shares, the
rarer the better; its meaning; and how seldom just that was told then, so that what came once isn't lost among a thousand moves. A move, a light or a face again and again within ten minutes
is one thing with its number. What's given stands in order of time. Prints numbers alone."""
import array
import bisect
import collections
import concurrent.futures
import datetime
import hashlib
import json
import math
import os
import pathlib
import subprocess
import sys
import tempfile

import answer
import at_that_time as time_of

MOST, WITHIN, AGAIN_MS = 200, 160, 10 * 60 * 1000
# What comes again and again: the rest stands once for each time, as its order tells something.
OFTEN = {"light", "body", "face_came", "face_gone", "facing", "facing_away", "near", "moved_back", "put_right", "health"}
# `WorldEventKind::in_words` of S+B, and the few it has no words for.
WORDS = {"arrived": "someone arrived", "left": "everyone left", "touch": "you were touched", "hand_on": "a hand took hold of you", "hand_off": "the hand let go",
         "face_came": "a face came into view", "face_gone": "a face went out of view", "facing": "someone turned to you", "facing_away": "someone turned away",
         "near": "someone came close", "moved_back": "someone moved back", "laughed": "someone laughed", "sudden_sound": "there was a sudden sound", "called": "someone said your name",
         "conversation": "a talk with you began", "conversation_over": "the talk with you ended", "room_quiet": "the room went quiet", "room_busy": "the room got busy",
         "air": "the air changed", "muted": "you were muted", "unmuted": "you were unmuted", "anew": "you began anew, and know nothing of the time just before",
         "put_right": "you saw that it was somebody else than you had thought"}
TO = {"person": ", to somebody else", "nobody": ", to nobody", "phone": ", on the phone", "self": ", to themselves", "radio": ", on the radio"}


def worded(entry, kept, whose):
    """(what sort of thing it is, how it is told), or none: what the talk's lines have already, and what has no words."""
    kind, plain = entry["kind"], lambda text: str(text).replace("_", " ").replace(".", " ")  # noqa: E731
    if kind == "heard":
        words, line = entry["heard"].get("words"), entry.get("ref")
        if not words or line in kept:
            return None
        return "heard", f"somebody said{answer.MARKS.get(whose.get(line), '')}{TO.get(entry.get('said_to'), ', not to you')}: {words}"
    if kind == "said":
        said = entry["said"]
        if said.get("answers") in kept or not said.get("text"):
            return None
        return "said", ("a skill of yours said: " if said["by"] == "skill" else "you said: ") + said["text"]
    if kind == "found":
        return "found", f"you looked, and saw: {entry['found']['what']}"
    if kind == "sign":
        return "sign", f"you were {plain(entry['sign']['what'])}"
    if kind == "turned":
        return "turned", f"{plain(entry['turned']['fact'])}: {'yes' if entry['turned']['so'] else 'no more'}"
    if kind == "outcome":
        went = entry["went"]
        if went["who"] == "voice" and went["what"] in ("say", "talk"):
            return None
        what = {"light": f"your light: {plain(went['what'])}", "body": f"you moved: {plain(went['what'])}"}.get(went["who"], f"you did: {plain(went['what'])}")
        if went["outcome"] != "did":
            what += {"cut": ", broken off", "dropped": ", meant and not done", "failed": ", tried and failed"}.get(went["outcome"], f", {went['outcome']}")
            what += f" ({plain(went['why'])})" if went.get("why") else ""
        elif went.get("by") == "person":
            what += ", by a person's hand or word"
        for change in went.get("changes") or []:
            what += f"; {change['thing']} changed" + (f" from {change['was']}" if "was" in change else "") + (f" to {change['now']}" if "now" in change else "")
        return "changes" if went.get("changes") else went["who"], what
    if kind == "health":
        return "health", "your health changed" + (f": {entry['ref'].replace(':', ', ')}" if entry.get("ref") else "")
    text = WORDS.get(kind)
    if kind == "touch" and entry.get("touched"):
        text += f", a {entry['touched'].get('gesture')} on the {entry['touched'].get('source')}"
    if kind == "air" and entry.get("ref"):
        text += f": {entry['ref']}"
    return text and (kind, text)


def table(entries, events, whose, out):
    fed = time_of.rows_of(events)
    kept = {name for event in fed if event["op"] == "append" for name in event["rows"]}
    by = {row["line"]: row["whose"] for row in time_of.rows_of(whose)}
    things, left = [], collections.Counter()
    for at, text, rows, _ in time_of.told(fed):
        text = text.split(" ", 1)[1]
        things.append({"at": at, "end": at, "times": 1, "sort": "note" if text.startswith("you wrote down") else "to you", "text": text, "rows": rows})
    last, seen = {}, {}
    for row in sorted(time_of.rows_of(entries), key=lambda row: row["at"]):
        entry = row["e"]
        # The same thing told by two rows, its second rounded otherwise.
        one = (entry["kind"], entry.get("n"), entry.get("ref"))
        if row["at"] - seen.get(one, -10**15) < 3000:
            left["twice"] += 1
            continue
        seen[one] = row["at"]
        told = worded(entry, kept, by)
        if not told:
            left[entry["kind"]] += 1
            continue
        sort, text = told
        before = last.get(text)
        if before and row["at"] - before["end"] <= AGAIN_MS and sort.split(" ")[0] in OFTEN:
            before["end"], before["times"] = row["at"], before["times"] + 1
            continue
        thing = {"at": row["at"], "end": row["at"], "times": 1, "sort": sort, "text": text, "rows": [name for name in (entry.get("ref"), row["row"]) if name]}
        things.append(thing)
        last[text] = thing
    things.sort(key=lambda thing: thing["at"])
    time_of.write(out, things)
    sorts = collections.Counter(thing["sort"].split(" ")[0] if thing["sort"] not in ("to you",) else "to you" for thing in things)
    print("things", len(things), "| other texts", len({thing["text"] for thing in things}), "|", dict(sorts.most_common(40)), "| left out", dict(left))


def mark(text):
    return hashlib.sha256(text.encode()).hexdigest()[:24]


def vectors(things, found, out, program, at_once=4):
    os.umask(0o077)
    texts = sorted({thing["text"] for thing in time_of.rows_of(things)} | {row["q"] for row in time_of.rows_of(found)})
    home = pathlib.Path(__file__).resolve().parent
    model = pathlib.Path(os.environ.get("SEMANTIC", home / "semantic"))
    sums = [hashlib.sha256((model / name).read_bytes()).hexdigest() for name in ("model.onnx", "tokenizer.json")]

    def part(mine):
        its = subprocess.run(["nice", "-n", "10", program, str(model), *sums], input="".join(json.dumps(text) + "\n" for text in mine), capture_output=True, text=True, check=True)
        return its.stdout.splitlines()
    parts = [texts[at::at_once] for at in range(at_once)]
    with concurrent.futures.ThreadPoolExecutor(at_once) as pool, open(out, "w", encoding="utf-8") as to:
        for mine, got in zip(parts, pool.map(part, parts), strict=True):
            for text, vector in zip(mine, got, strict=True):
                to.write(f"{mark(text)}\t{vector}\n")
    print("texts with a meaning", len(texts))


def joined(question, places, things, have, of, asked_of):
    """`places` in the order they're wanted."""
    asked = time_of.words(question)
    shared = {at: asked & have[at] for at in places}
    many = collections.Counter(word for its in shared.values() for word in its)
    texts = collections.Counter(things[at]["text"] for at in places)
    words = {at: sum(1 / many[word] for word in its) for at, its in shared.items() if its}
    close = {text: math.sumprod(asked_of, of[text]) for text in texts}
    worth = collections.defaultdict(float)
    for of_it in ({at: -its for at, its in words.items()}, {at: -close[things[at]["text"]] for at in places}, {at: texts[things[at]["text"]] for at in places}):
        place, before = 0, None
        for n, (at, its) in enumerate(sorted(of_it.items(), key=lambda one: one[1])):
            # What is worth the same has the same place.
            place, before = (place if its == before else n), its
            worth[at] += 1 / (61 + place)
    return sorted(places, key=lambda at: (-worth[at], at))


def line(thing):
    at = lambda ms: f"{datetime.datetime.fromtimestamp(ms / 1000, answer.ZONE):%H:%M:%S}"  # noqa: E731
    return f"{at(thing['at'])} {thing['text']}" if thing["times"] == 1 else f"{at(thing['at'])} to {at(thing['end'])}, {thing['times']} times: {thing['text']}"


def block(head, things):
    day, out = None, [head]
    for thing in things:
        its = f"{datetime.datetime.fromtimestamp(thing['at'] / 1000, answer.ZONE):%A, %-d %B}"
        if its != day:
            out.append(f"  on {its}:")
        out.append(f"  - {line(thing)}")
        day = its
    return "\n".join(out if things else [*out, "  nothing"])


def lay(things, found, times, meanings, out, *proofs):
    things, rows, when = time_of.rows_of(things), time_of.rows_of(found), {row["id"]: row for row in time_of.rows_of(times)}
    of_mark = {}
    with open(meanings, encoding="utf-8") as lines:
        for one in lines:
            name, vector = one.rstrip("\n").split("\t")
            of_mark[name] = array.array("d", json.loads(vector))
    of = {thing["text"]: of_mark[mark(thing["text"])] for thing in things}
    have, at, every = [time_of.words(thing["text"]) for thing in things], [thing["at"] for thing in things], list(range(len(things)))
    after = []
    for row in rows:
        if "failed" in row:
            after.append(row)
            continue
        asked_of, its = of_mark[mark(row["q"])], when.get(row["id"]) or {}
        blocks, given, within = [], [], []
        # One stretch, or `either_half.py`'s two: the room is the same for both together.
        spans = [[datetime.datetime.strptime(one[name], time_of.AS).replace(tzinfo=answer.ZONE) for name in ("from", "until")] for one in its.get("stretches") or ([its] if its.get("from") else [])]
        if spans:
            within = sorted({place for begins, ends in spans for place in every[:bisect.bisect_left(at, (ends.timestamp() + 60) * 1000)] if things[place]["end"] >= begins.timestamp() * 1000})
            got = sorted(within if len(within) <= WITHIN else joined(row["q"], within, things, have, of, asked_of)[:WITHIN])
            whole = "all" if len(got) == len(within) else f"{len(got)} of the {len(within)} things"
            named = ", or ".join(f"from {begins:%A, %-d %B, %H:%M} to {ends:%A, %-d %B, %H:%M}" for begins, ends in spans)
            blocks.append(block(f"{named}, the time they ask about, {whole} that happened, that was said or that you wrote down:", [things[place] for place in got]))
            given += got
        taken = set(within)
        rest = [place for place in every if place not in taken]
        other = sorted(joined(row["q"], rest, things, have, of, asked_of)[:MOST - WITHIN if spans else MOST])
        blocks.append(block(f"from {'other times' if spans else 'all these days'}, what comes nearest to the question:", [things[place] for place in other]))
        given += other
        after.append({**row, "thinking_back": blocks, "whose": {}, "rows": sorted({name for place in given for name in things[place]["rows"]}),
                      "laid": {"within": len(within), "told": len(given), "letters": sum(map(len, blocks)), "sorts": dict(collections.Counter(things[place]["sort"].split(" ")[0] for place in given))}})
    time_of.write(out, after)
    some = [row["laid"] for row in after if "laid" in row]
    middle = lambda all_: sorted(all_)[len(all_) // 2] if all_ else "-"  # noqa: E731
    timed = [one for one in some if one["within"]]
    print("questions", len(after), "| with something in the time they name", len(timed), "| things there, middle", middle([one["within"] for one in timed]), "| more there than fit", sum(one["within"] > WITHIN for one in timed),
          "| told, most", max(one["told"] for one in some), "| letters, middle", middle([one["letters"] for one in some]), "most", max(one["letters"] for one in some))
    print("what was told, all questions together:", dict(sum((collections.Counter(one["sorts"]) for one in some), collections.Counter()).most_common(20)))
    in_all = {name for thing in things for name in thing["rows"]}
    for path in proofs:
        proof = {row["id"]: set(row["rows"]) for row in time_of.rows_of(path) if row["rows"]}
        print("proofs", len(proof), "| among all things", sum(bool(its & in_all) for its in proof.values()), "| before the model now", sum(bool(proof.get(row["id"], set()) & set(row["rows"])) for row in after if "laid" in row))


def test():
    day = datetime.datetime(2026, 12, 30, 15, 0, tzinfo=answer.ZONE).timestamp() * 1000
    ms = lambda minute: int(day + minute * 60000)  # noqa: E731
    entry = lambda minute, kind, **more: {"at": ms(minute), "end": ms(minute), "row": f"r{minute}", "e": {"kind": kind, "n": int(minute * 10), **more}}  # noqa: E731
    went = lambda what, who="light", outcome="did", **more: {"who": who, "what": what, "outcome": outcome, **more}  # noqa: E731
    entries = [entry(1, "heard", ref="h1", heard={"words": "Is it clean?"}), entry(2, "heard", ref="h2", said_to="phone", heard={"words": "See you at six."}), entry(3, "heard", ref="h3", heard={}),
               entry(4, "found", found={"what": "a green bottle stands by the lamp"}), entry(5, "arrived"), entry(5.01, "arrived"), entry(6, "said", ref="s", said={"by": "lamp", "text": "It is.", "answers": "h1"}),
               *(entry(10 + n, "outcome", ref=f"o{n}", went=went("light.warm")) for n in range(5)), entry(40, "outcome", ref="p", went=went("light.warm")),
               entry(41, "outcome", ref="q", went=went("light", outcome="dropped", why="outranked")), entry(42, "outcome", ref="v", went=went("set_volume", "actions", changes=[{"thing": "your volume", "was": "50", "now": "70"}]))]
    entries[5]["e"]["n"] = entries[4]["e"]["n"]
    events = [{"at": ms(1), "op": "append", "line": "h1", "heard": "Is it clean?", "said": "It is.", "rows": ["h1", "a1"], "whose": None}, {"at": ms(8), "op": "note", "text": "a calm hour", "rows": ["n1"], "id": "i", "cause": "c"}]
    row = {"now_ms": ms(4000), "standing": "", "standing_rows": [], "thinking_back": ["old"], "rows": ["o"], "whose": {"1": "typed"}, "ms": 1}
    with tempfile.TemporaryDirectory() as folder:
        place = lambda name: str(pathlib.Path(folder) / name)  # noqa: E731
        for name, its in (("entries", entries), ("events", events), ("whose", [{"line": "h2", "whose": "played"}]), ("found", [{"id": 1, "q": "Where was the bottle?", **row}, {"id": 2, "q": "How loud were you?", **row}, {"id": 3, "q": "x", "failed": "late", "ms": 1}]),
                          ("times", [{"id": 1, "from": "2026-12-30 15:03", "until": "2026-12-30 15:12"}, {"id": 2, "from": None, "until": None}])):
            time_of.write(place(name), its)
        table(place("entries"), place("events"), place("whose"), place("table"))
        texts = [line(thing)[9:] for thing in time_of.rows_of(place("table"))]
        assert texts == ["somebody said: Is it clean? (you answered then: It is.)", "somebody said [played], on the phone: See you at six.", "you looked, and saw: a green bottle stands by the lamp", "someone arrived",
                         "you wrote down: a calm hour", "to 15:14:00, 5 times: your light: light warm", "your light: light warm", "your light: light, meant and not done (outranked)",
                         "you did: set volume; your volume changed from 50 to 70"], texts
        stand_in = pathlib.Path(folder) / "embed"
        stand_in.write_text("#!/usr/bin/env python3\nimport json,sys\nfor one in sys.stdin:\n    t=json.loads(one).lower()\n    print([1.0*('bottle' in t), 1.0*('loud' in t or 'volume' in t), 0.1])\n")
        stand_in.chmod(0o700)
        (pathlib.Path(folder) / "model.onnx").write_text("m")
        (pathlib.Path(folder) / "tokenizer.json").write_text("t")
        os.environ["SEMANTIC"] = folder
        time_of.write(place("proofs"), [{"id": 1, "rows": ["r4"]}, {"id": 2, "rows": ["nowhere"]}])
        vectors(place("table"), place("found"), place("vectors"), str(stand_in), 2)
        del os.environ["SEMANTIC"]
        lay(place("table"), place("found"), place("times"), place("vectors"), place("out"), place("proofs"))
        one, two, three = time_of.rows_of(place("out"))
        text = answer.messages(one)[1]["content"]
        # The warm light began within the stretch; the line of 15:01 comes from other times.
        assert "15:04:00 you looked, and saw: a green bottle" in text and one["laid"]["within"] == 4 and text.index("green bottle") < text.index("Is it clean") and "r4" in one["rows"] and "- old" not in text, one["laid"]
        assert two["laid"]["within"] == 0 and two["laid"]["told"] == 9 and three["failed"] == "late"
        # Two stretches: what lies in either, and nothing twice.
        half = lambda first, last: {"from": f"2026-12-30 {first}", "until": f"2026-12-30 {last}"}  # noqa: E731
        time_of.write(place("times"), [{"id": 1, "stretches": [half("15:03", "15:12"), half("15:39", "15:41"), half("15:03", "15:05")]}])
        lay(place("table"), place("found"), place("times"), place("vectors"), place("out"))
        one = time_of.rows_of(place("out"))[0]
        assert one["laid"]["within"] == 6 and "15:12, or from Wednesday, 30 December, 15:39" in one["thinking_back"][0], one["laid"]
        got = joined("How loud were you?", list(range(9)), time_of.rows_of(place("table")), [set()] * 9, {t["text"]: [float("volume" in t["text"])] for t in time_of.rows_of(place("table"))}, [1.0])
        assert got[0] == 8
    print("test ok")


if __name__ == "__main__":
    given = sys.argv[1:]
    if given == ["--test"]:
        test()
    elif given[:1] in (["table"], ["vectors"]) and len(given) == 5:
        (table if given[0] == "table" else vectors)(*given[1:])
    elif given[:1] == ["lay"] and len(given) >= 6:
        lay(*given[1:])
    else:
        sys.exit(__doc__)
