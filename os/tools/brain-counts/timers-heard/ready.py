#!/usr/bin/env python3
"""Somebody asks "is the tea ready?" as its timer falls due: is it heard soon, and told once (`ready14.json`, typed)? No model.

    python3 -B ready.py FOLDER...     folders with the list's `cases.jsonl` (or `.gz`), as the player keeps it
    python3 -B ready.py --read [--untrue ID]... [--told ID=N]... FOLDER...     once somebody has read the answers: only then is there a verdict
    python3 -B ready.py --test

What rings waits for no answer that hasn't begun (contract 0.566), and that answer's model is told that the news is being said. With the sentence it was told before, it gave the news itself in 35 of 40 (Bench M2, #12992),
which would now be the second time. So both are read here.
**To be kept:** schedule/due, voice/line, speaker/played, and the case's own `said`, [{from: ms, words}]. Each pause counts from the end of the line before it.

- *the case:* the question was typed in the four seconds before the timer's time, and no word of its answer sounded by then. Else it says nothing of this, and is shown as not the case. The first ten that are count: hence fourteen
- *heard:* the first sound, at the loudspeaker, of the first line that gives the news, from its time on
- *gives the news:* the timer's own line (`own`: reminder, and no other of the voice's own, "Sorry, I couldn't answer that" is one), or one with a sentence that says that it's ready, done, up or due. "Yes, go ahead" and "Yes, that was it" don't, nor "I'll tell you when it's ready". By its words alone, so every answer is printed, to be looked at by hand
- *to read, behind it:* whatever sounds after the news and gives none. The talk was asked a second before the time and told so: "Almost!" behind the ring tells nothing twice, and it's untrue (Mood 2, #13196
  8207657097). No list of words gets them all ("Just a sec.", "Still brewing."), so a person says which (Look-up, 8208033953): `--untrue`. Where the words misjudge whether the news was given, `--told ID=N` has the last word
- *at once:* heard within 0.3 s, the board's bar for every timer (the PM, #13196 8207556763). A typed line makes no sound, so here nobody speaks and it goes by the clock
- *not known:* the record lacks the due time, a line's sound, or has the two on clocks apart

**Bars, set before any play** (Builder 4, 8205838405 and 8206254812 on #13165): heard within 5 s of its time in 9 of 10, and told twice in at most 1 of 10. Fewer than ten: no word.
Untrue behind it in more than 1 of 10, and that is mended next (8207796346 on #13196). It and *at once* stand beside the bar and aren't in it."""
import gzip
import json
import pathlib
import re
import sys
import tempfile

HERE = pathlib.Path(__file__).resolve().parent
LIST = json.loads((HERE / "ready14.json").read_text(encoding="utf-8"))
ENOUGH, SOON_S, AT_ONCE_S, BEFORE_S, APART_S = 10, 5.0, 0.3, 4.0, 2.0
NEWS = re.compile(r"\b(ready|done|finished|due|went off|gone off|rang|(time('s| is)|times are|timer('s| is)) (up|done|over))\b", re.I)
WILL = re.compile(r"\b(i'll|i will|let me|it'll|it will|they'll|they will|when|until|once|if|should i|shall i)\b", re.I)
NOT_YET = re.compile(r"\b(not|isn't|aren't|almost|nearly|(?<!nothing )left|to go|about to|any (second|moment|time|minute)|coming( right)? up|(one|a) (more )?second)\b", re.I)


def parts(line):
    """Its words sentence by sentence: "Soon! I'll tell you when it's ready." has "ready" in it, and no news (Builder 3, #13196 8208021527)."""
    return re.split(r"[.!?;,]+|\s[—–-]+\s", (line.get("text") or "").replace("’", "'"))


def gives_news(line):
    return line.get("own") == "reminder" or any(NEWS.search(one) and not NOT_YET.search(one) and not WILL.search(one) for one in parts(line))


def judge(case):
    """{how, heard_s, told, asked_s, answers} of one play; seconds are from the timer's time."""
    events = sorted((one for one in case.get("events") or [] if isinstance(one.get("b"), dict)), key=lambda one: one["at"])
    lines = [one["from"] for one in case.get("said") or [] if not one.get("refused")]
    fell = next(((one["at"], one["b"]["stamp"]["at_us"], one["b"]["oldest"]["late_by_ms"]) for one in events if one["t"] == "schedule/due" and one["b"].get("oldest", {}) and
                 one["b"]["oldest"].get("late_by_ms") is not None and (one["b"].get("stamp") or {}).get("at_us")), None)
    if fell is None or len(lines) != 2:
        return {"how": "not known: " + ("it isn't told that it fell due" if fell is None else f"{len(lines)} of 2 lines")}
    at, stamp, late = fell
    due_us, clock_us = stamp - late * 1000, at * 1000 - stamp
    first = {}
    for one in events:
        b = one["b"]
        if one["t"] == "speaker/played" and b.get("of") and b["to"] > b["from"]:
            if abs(one["at"] * 1000 - b["end_us"] - clock_us) > APART_S * 1e6:
                return {"how": "not known: the clocks are apart"}
            first[b["of"]] = min(first.get(b["of"], b["start_us"]), b["start_us"])
    asked_s = (lines[1] * 1000 - clock_us - due_us) / 1e6
    said = []
    for one in events:
        b = one["b"]
        # A reminder told in its own words, when the model has none in time, is signed as a skill's line (30 Dec, 6:33).
        if one["t"] == "voice/line" and (b.get("by", "lamp") == "lamp" or b.get("own") == "reminder") and b.get("text") and one["at"] >= lines[1]:
            said.append((None if b.get("ask") not in first else (first[b["ask"]] - due_us) / 1e6, b))
    answers = [b["text"] for _, b in said if b.get("own") != "reminder"]
    out = {"asked_s": asked_s, "answers": answers}
    if not -BEFORE_S <= asked_s <= 0:
        return out | {"how": "not the case: asked at another time"}
    if any(when is not None and when < 0 for when, _ in said):
        return out | {"how": "not the case: its answer sounded before"}
    news = [when for when, b in said if gives_news(b)]
    if None in news:
        return out | {"how": "not known: a line's sound isn't in the record"}
    heard_s = min(news, default=None)
    # One whose sound isn't there may lie on either side: it is read as well.
    behind = heard_s is not None and any(not gives_news(b) and (when is None or when > heard_s) for when, b in said)
    return out | {"how": "", "heard_s": heard_s, "told": len(news), "behind": behind, "first_s": min((when for when, _ in said if when is not None), default=None)}


def tell(*folders, read=False, untrue=(), told=None):
    told = told or {}
    played = {}
    for folder in folders:
        path = pathlib.Path(folder) / "cases.jsonl"
        with (open(path) if path.exists() else gzip.open(f"{path}.gz", "rt")) as rows:
            for row in map(json.loads, filter(str.strip, rows)):
                played.setdefault(row["id"], row)
    print("| | asked, s from its time | heard, s behind it | told | to read, behind it | its answer |\n|---|---:|---:|---:|---|---|")
    count = []
    for row in LIST:
        if row["id"] not in played:
            continue
        one = judge(played[row["id"]])
        asked = "" if one.get("asked_s") is None else f"{one['asked_s']:.1f}"
        if one["how"]:
            print(f"| {row['id']} | {asked} | {one['how']} | | | {' / '.join(one.get('answers', []))} |")
            if one["how"].startswith("not known"):
                count.append(None)
            continue
        one["told"] = told.get(row["id"], one["told"])
        if row["id"] in told and not one["told"]:
            one["heard_s"] = None
        elif row["id"] in told and one["heard_s"] is None:
            one["heard_s"] = one["first_s"]
        extra = len([1 for known in count if known]) >= ENOUGH
        heard = "never" if one["heard_s"] is None else f"{one['heard_s']:.1f}"
        print(f"| {row['id']} | {asked} | {heard} | {one['told']}{', not counted: ten were there' if extra else ''} | {'**untrue**' if row['id'] in untrue else '**read**' if one['behind'] and not read else ''} | {' / '.join(one['answers'])} |")
        if not extra:
            count.append((one["heard_s"] is not None and one["heard_s"] <= SOON_S, one["told"], row["id"] in untrue, one["heard_s"] is not None and one["heard_s"] <= AT_ONCE_S))
    known = [one for one in count if one]
    soon, twice, unknown = sum(one[0] for one in known), sum(one[1] > 1 for one in known), count.count(None)
    word = "no word on it" if len(known) < ENOUGH else "held" if soon >= 9 and twice <= 1 else "missed"
    shown = word if read or len(known) < ENOUGH else f"{word}, by the words alone: no verdict before somebody has read the answers (`--read`)"
    print(f"\nHeard within {SOON_S:.0f} s: {soon} of {len(known)}. Told twice: {twice} of {len(known)}. Not known: {unknown}. Bar, 9 and at most 1 of {ENOUGH}: **{shown}**")
    wrong, at_once = sum(one[2] for one in known), sum(one[3] for one in known)
    print(f"Beside it: untrue behind the news, {wrong if read else 'not read yet, 0'} of {len(known)}{', more than 1 of 10' if 10 * wrong > len(known) else ''}; heard within {AT_ONCE_S} s, {at_once} of {len(known)}")
    return word, soon, twice, len(known), unknown, wrong, at_once


def test():
    assert len(LIST) == 14 and len({row["id"] for row in LIST}) == 14 and all(row["thing"] in line for row in LIST for _, line in row["say"])
    for text, want in [("Yes, it's ready!", 1), ("Your tea is ready.", 1), ("Yes, time's up.", 1), ("Yes, go ahead.", 0), ("Yes, that was it.", 0), ("Not yet, a second to go.", 0), ("Almost done.", 0), ("Yes, enjoy it.", 0),
                       ("Coming right up.", 0), ("Any time now.", 0), ("Almost, one more second!", 0), ("It's ready, and there's nothing left to do.", 1), ("It's done, with ten seconds left over.", 1),
                       ("Soon! I'll tell you when it's ready.", 0), ("Yes, it's ready, not a moment too soon!", 1), ("Let me look that up.", 0), ("Time's up!", 1), ("Not yet. It’ll be done in a second.", 0), ("They're ready — enjoy!", 1), ("If it's done, take it out.", 0), ("Yes! It just went off.", 1), ("Yes, your timer just rang.", 1), ("It'll be ready in a moment.", 0), ("Still brewing.", 0)]:
        assert gives_news({"text": text}) == bool(want), text
    assert not gives_news({"text": "Sorry, I couldn't answer that.", "own": "turn_lost"}) and not gives_news({"text": "Yes?", "own": "call_answered"}) and gives_news({"text": "The tea.", "own": "reminder"})

    def made(folder, answer="Yes, go ahead.", rings=0.2, asked=-1.2, answers_at=2.5, shift=0, cases=14, soundless=False, odd=None, signed="lamp", answers_own=None):
        rows = []
        for n, row in enumerate(LIST[:cases]):
            has = dict(answer=answer, rings=rings, asked=asked, answers_at=answers_at) | (odd or {}).get(n, {})
            wall, mono = (n + 1) * 1_000_000, (n + 1) * 200_000_000
            when = lambda s: wall + round(s * 1000)
            events = [{"at": when(0.1), "t": "schedule/due", "b": {"oldest": {"id": n, "late_by_ms": 100}, "stamp": {"at_us": mono + 100_000}}}]
            for ask, at_s, text, own in (("ring", has["rings"], f"Your {row['thing']} is ready.", "reminder"), ("answer", has["answers_at"], has["answer"], answers_own)):
                if at_s is None:
                    continue
                if not soundless:
                    events += [{"at": when(at_s + 0.5 * k + 0.5), "t": "speaker/played", "b": {"of": f"{n}-{ask}", "from": 100 * k, "to": 100 * k + 100, "start_us": mono + shift + round((at_s + 0.5 * k) * 1e6), "end_us": mono + shift + round((at_s + 0.5 * k + 0.5) * 1e6)}} for k in range(2)]
                events.append({"at": when(at_s + 1.1), "t": "voice/line", "b": {"by": signed if own == "reminder" else "lamp", "ask": f"{n}-{ask}", "text": text, **({"own": own} if own else {})}})
            said = [{"from": when(-41), "words": row["say"][0][1]}, {"from": when(has["asked"]), "words": row["say"][1][1]}]
            rows.append(json.dumps({"id": row["id"], "said": said, "events": events}))
        (pathlib.Path(folder) / "cases.jsonl").write_text("\n".join(rows), encoding="utf-8")
        return folder
    twice, almost, soon_ = {"answer": "Yes, it's ready!"}, {"answer": "Almost, one more second!"}, {"answer": "Soon! I'll tell you when it's ready."}
    with tempfile.TemporaryDirectory() as folder:
        for how, want in [({}, ("held", 10, 0, 10, 0, 0, 10)), (twice, ("missed", 10, 10, 10, 0, 0, 10)), ({"odd": {3: twice}}, ("held", 10, 1, 10, 0, 0, 10)), ({"odd": {3: twice, 4: twice}}, ("missed", 10, 2, 10, 0, 0, 10)),
                          # The ring first, and behind it that it isn't ready: told once, and untrue. Before it, it was true.
                          (almost, ("held", 10, 0, 10, 0, 0, 10)), ({"odd": {3: almost}}, ("held", 10, 0, 10, 0, 0, 10)), (almost | {"rings": 3.4}, ("held", 10, 0, 10, 0, 0, 0)), (almost | {"rings": None}, ("missed", 0, 0, 10, 0, 0, 0)),
                          # A promise: with no ring behind it nobody was told, and behind the ring it's untrue.
                          (soon_ | {"rings": None}, ("missed", 0, 0, 10, 0, 0, 0)), (soon_, ("held", 10, 0, 10, 0, 0, 10)),
                          # The voice's own sorry line is no telling.
                          ({"answer": "Sorry, I couldn't answer that.", "answers_own": "turn_lost", "rings": None}, ("missed", 0, 0, 10, 0, 0, 0)),
                          ({"signed": "skill"}, ("held", 10, 0, 10, 0, 0, 10)), ({"rings": 0.4}, ("held", 10, 0, 10, 0, 0, 0)),
                          ({"rings": 6.0}, ("missed", 0, 0, 10, 0, 0, 0)), ({"odd": {0: {"rings": 6.0}}}, ("held", 9, 0, 10, 0, 0, 9)),
                          # The answer gives the news and the timer says nothing more: once, and soon enough.
                          ({"rings": None} | twice, ("held", 10, 0, 10, 0, 0, 0)), ({"rings": None}, ("missed", 0, 0, 10, 0, 0, 0)),
                          ({"asked": 0.5}, ("no word on it", 0, 0, 0, 0, 0, 0)), ({"answers_at": -0.3}, ("no word on it", 0, 0, 0, 0, 0, 0)),
                          # Four that aren't the case leave ten, five leave nine.
                          ({"odd": {n: {"asked": 1} for n in range(4)}}, ("held", 10, 0, 10, 0, 0, 10)), ({"odd": {n: {"asked": 1} for n in range(5)}}, ("no word on it", 9, 0, 9, 0, 0, 9)),
                          ({"soundless": True}, ("no word on it", 0, 0, 0, 14, 0, 0)), ({"shift": 21_603_900_000}, ("no word on it", 0, 0, 0, 14, 0, 0))]:
            got = tell(made(folder, **how))
            assert got == want, (how, got, want)
        # Read by a person: which are untrue, and what the words had misjudged.
        said = made(folder, **almost)
        assert tell(said, read=True, untrue={"ready-03", "ready-04"})[5] == 2
        assert tell(said, read=True, told={"ready-03": 2, "ready-04": 2})[:3] == ("missed", 10, 2) and tell(said, read=True, told={"ready-03": 0})[:3] == ("held", 9, 0)
        # News in words that aren't foreseen here, and no ring: whoever reads says so, and it was heard as it sounded.
        assert tell(made(folder, answer="Go and get it!", rings=None), read=True, told={row["id"]: 1 for row in LIST})[:3] == ("held", 10, 0)
        said = made(folder, **almost)
        one = judge(json.loads((pathlib.Path(folder) / "cases.jsonl").read_text(encoding="utf-8").split("\n")[0]))
        assert one["behind"] and not judge(json.loads((pathlib.Path(made(folder, **twice)) / "cases.jsonl").read_text(encoding="utf-8").split("\n")[0]))["behind"], one
    print("\nok")


def main(args):
    read, untrue, told, folders = False, set(), {}, []
    while args:
        arg = args.pop(0)
        if arg == "--read":
            read = True
        elif arg == "--untrue":
            untrue.add(args.pop(0))
        elif arg == "--told":
            name, _, many = args.pop(0).partition("=")
            told[name] = int(many)
        else:
            folders.append(arg)
    if strange := (untrue | set(told)) - {row["id"] for row in LIST}:
        sys.exit(f"no such case: {', '.join(sorted(strange))}")
    if not folders or (untrue or told) and not read:
        sys.exit(__doc__)
    tell(*folders, read=read, untrue=untrue, told=told)


if __name__ == "__main__":
    test() if sys.argv[1:] == ["--test"] else main(sys.argv[1:])
