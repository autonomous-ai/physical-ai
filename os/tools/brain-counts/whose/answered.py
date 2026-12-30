#!/usr/bin/env python3
"""A line counts as the lamp's: did it say a word, or only look up?

  answered.py FOLDER             one play of a list: each case, and the kinds
  answered.py --beside OLD NEW   the same list on two builds, without `[quiet]` offered on every line and with it: the bars
  answered.py --test             the script by itself

It reads `whose-40`, `about-30`, `greets20` and `yes-and-behind`, by the cases' own names. `whose.py` and `about.py` say whether a line was taken; since a line that was taken may end in a look
(the PM on #13196, 30 Dec, 19:11), that is no longer whether anybody heard the lamp. For the line each case is about, one of:

  a word      a line of the lamp's is said to it (`voice/line`), or something was done for it (`acts` of its `mind/decision`; a move of the body alone is none, as every look and tilt stands there too)
  only looked it was taken, and the talk chose to say nothing. Its decision's `quiet` is `only_looked`; before 7e9477281b it was `model_empty`, as where the model wrote nothing at all; the journal alone parts the two ("quiet was chosen",
              "no word came"). With no journal line on it, it counts as only looked
  went silent it was taken, and nothing was heard for another reason: no word came, the answer was written and nobody heard it (`unsaid`), a newer line, a stop. That isn't `[quiet]`'s doing, and is told beside it
  not taken   its last settled `call/verdict` is not open
  not known   no line was read of the clip, its verdict isn't settled, or it was taken and no decision on it is there. *What nobody recorded is no silence.*

A spoken line is a clip's by when it sounded; a typed one by when it came. An answer is a line's by the id it names, or by the decision that asked for it, never by the clock; one given to several lines at once is each one's.

Bars, set before any play. (1) Of the lines that want a word, none is taken and only looked at: no greeting, no answer to the lamp's question, none of the others. "Not taken" is told beside it: that's the
judge's or the ear's. (2) Of the lines that want none, at most half as many get a word as without it. Fewer than four there without it: the list doesn't show the fault, and says nothing of (2).
Fewer than eight known of a kind on either build: no verdict on that kind. Only cases known on both are held against each other. It prints no word that was heard or said."""
import gzip
import json
import pathlib
import re
import sys
import tempfile

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
from whose import lies_in, of, sounded  # noqa: E402

# By the case's name: the kind, whether it wants a word, and which clips it is about.
KINDS = {"murmur": (False, "last"), "first": (True, "last"), "answer": (True, "last"), "again": (True, "any of two"), "another-lamp": (False, "each"), "this-lamp": (False, "each"), "to-it": (True, "last"),
         "greets": (True, "last"), "about": (False, "each"), "yes": (True, "last"), "behind": (True, "last")}
WORD, LOOKED, SILENT, NOT, UNKNOWN = "a word", "only looked", "went silent", "not taken", "not known"
CHOSE = ("only_looked", "model_empty", "acted")
ENDED = re.compile(r"pai-mind: line (\S+): .*first words none.*; (quiet was chosen|no word came)")
TYPED_MS = 3000


def record(folder):
    """The spans of the spoken lines, when each typed one came, the last settled verdict, and per line: whether it was decided on, and whether a word or a deed came of it."""
    typed, taken, decided, done, of_ask, said = {}, {}, {}, set(), {}, []
    for row in of(folder, "bus.jsonl"):
        if row.get("t") not in ("hearing/line", "call/verdict", "mind/decision", "voice/line"):
            continue
        body = row["b"] if isinstance(row["b"], dict) else json.loads(row["b"])
        if row["t"] == "hearing/line":
            if body.get("opened") == "typed":
                typed.setdefault(body["line"], row["at"])
        elif row["t"] == "call/verdict":
            if body.get("settled"):
                taken[body["line"]] = bool((body.get("called") or {}).get("open"))
        elif row["t"] == "mind/decision":
            # One answer may be to several lines (`also`): what came of it came of each.
            its = [body.get("cause_id"), *(body.get("also") or [])]
            of_ask[body.get("id")] = its
            for line in its:
                decided[line] = body.get("quiet")
            if any(act.get("actor") != "body" for act in body.get("acts") or []):
                done.update(its)
        elif body.get("text") or body.get("private_read"):
            said.append((body.get("answers"), body.get("ask") or ""))
    for answers, ask in said:
        its = of_ask.get(re.sub(r"(-p\d+)?-s\d+$", "", ask), [])
        done.update(its)
        done.add(answers)
    others = {line: its for its in of_ask.values() for line in its if len(its) > 1}
    for name in sorted(pathlib.Path(folder).glob("journal.txt*")):
        with (gzip.open if name.suffix == ".gz" else open)(name, "rt", errors="replace") as lines:
            for found in filter(None, map(ENDED.search, lines)):
                for line in others.get(found[1], [found[1]]) if found[2] == "no word came" else []:
                    if decided.get(line) == "model_empty":
                        decided[line] = "no word came"
    return sounded(folder), typed, taken, decided, done - {None}


def one(clip, spans, typed, taken, decided, done, after=0):
    if not clip.get("from"):
        return UNKNOWN
    if clip.get("from") == clip.get("to"):
        near = sorted((at, line) for line, at in typed.items() if -500 <= at - clip["from"] <= TYPED_MS)
        its = [near[0][1]] if near else []
    else:
        its = [line for line in lies_in(clip, spans) if spans[line][0] >= after]
    ways = set()
    for line in its:
        if line in done:
            ways.add(WORD)
        elif taken.get(line) is None:
            ways.add(UNKNOWN)
        else:
            ways.add(NOT if not taken[line] else UNKNOWN if line not in decided else LOOKED if decided[line] in CHOSE else SILENT)
    return next((way for way in (WORD, UNKNOWN, LOOKED, SILENT, NOT) if way in ways), UNKNOWN)


def kind_of(name):
    kind = re.sub(r"-\d+$", "", name or "")
    return kind if kind in KINDS else None


def case_end(kind, clips, rec):
    want, which = KINDS[kind]
    if not clips:
        return UNKNOWN
    # The call before it isn't the line itself: one that holds both can't be told.
    after = clips[-2]["to"] - 300 if kind in ("murmur", "answer", "yes", "behind") and len(clips) > 1 and clips[-2].get("to") else 0
    ends = [one(clip, *rec, after) for clip in (clips if which == "each" else clips[-2:] if which == "any of two" else clips[-1:])]
    return next(way for way in (WORD, UNKNOWN, LOOKED, SILENT, NOT) if way in ends)


def read(folder):
    rec, out = record(folder), []
    for case in of(folder, "cases.jsonl"):
        if kind := kind_of(case.get("id")):
            out.append((kind, case["id"], case_end(kind, case.get("said") or [], rec)))
    if not out or len({name for _, name, _ in out}) != len(out):
        raise SystemExit("none of the four lists, or a case twice")
    return out


def table(play):
    print("| | wants | a word | only looked | went silent | not taken | not known |\n|---|---|---:|---:|---:|---:|---:|")
    for kind in dict.fromkeys(k for k, _, _ in play):
        ends = [end for k, _, end in play if k == kind]
        print(f"| {kind} | {'a word' if KINDS[kind][0] else 'none'} | " + " | ".join(str(ends.count(way)) for way in (WORD, LOOKED, SILENT, NOT, UNKNOWN)) + " |")


def verdicts(old, new):
    known = [{name for _, name, end in play if end != UNKNOWN} for play in (old, new)]
    out = []
    for kind in dict.fromkeys(k for k, _, _ in new):
        both = [[end for k, name, end in play if k == kind and name in known[0] & known[1]] for play in (old, new)]
        # What was lost is lost, however few cases there are.
        lost = sum(end == LOOKED for k, _, end in new if k == kind)
        if KINDS[kind][0]:
            fewer = len([end for k, _, end in new if k == kind and end not in (UNKNOWN, SILENT)]) < 8
            out.append((kind, f"MISSED: {lost} only looked at" if lost else "NO VERDICT: fewer than eight known" if fewer else "HELD"))
        elif len(both[0]) < 8:
            out.append((kind, "NO VERDICT: fewer than eight known on both"))
        else:
            was, now = (side.count(WORD) for side in both)
            out.append((kind, f"NO VERDICT: a word at only {was} without it" if was < 4 else f"{'HELD' if 2 * now <= was else 'MISSED'}: a word at {was}, now {now}"))
    return out


def test():
    clip, call = {"from": 9000, "to": 9500}, {"from": 1000, "to": 2000}
    spans = {"a": (1100, 2000), "b": (9000, 9500)}
    chose = {"b": "model_empty"}
    for taken, decided, done, want in (({"b": True}, {"b": None}, {"b"}, WORD), ({"b": True}, chose, set(), LOOKED), ({"b": True}, {"b": "only_looked"}, set(), LOOKED), ({"b": True}, {"b": "unsaid"}, set(), SILENT), ({"b": True}, {"b": "model_failed"}, set(), SILENT), ({"b": False}, {}, set(), NOT),
                                       ({"b": True}, {}, set(), UNKNOWN), ({}, chose, set(), UNKNOWN), ({"a": True, "b": True}, {"a": None, "b": "model_empty"}, {"a"}, LOOKED)):
        assert one(clip, spans, {}, taken, decided, done) == want, (taken, decided, done)
    assert one(clip, {"a": (1100, 2000)}, {}, {"a": True}, {"a": None}, {"a"}) == UNKNOWN, "nobody read a line of it"
    assert case_end("murmur", [call, clip], ({"a": (1100, 9500)}, {}, {"a": True}, {"a": None}, {"a"})) == UNKNOWN, "one line holds the call too"
    typed = {"from": 5000, "to": 5000}
    assert one(typed, {}, {"t": 5100, "u": 7000}, {"t": True, "u": True}, {"t": "model_empty", "u": None}, {"u"}) == LOOKED
    assert case_end("again", [call, clip], (spans, {}, {"a": False, "b": True}, {"b": None}, {"b"})) == WORD
    assert case_end("this-lamp", [call, clip], (spans, {}, {"a": False, "b": True}, {"b": "model_empty"}, set())) == LOOKED

    with tempfile.TemporaryDirectory() as folder:
        def row(topic, at, **body):
            return json.dumps({"t": topic, "at": at, "b": body})
        rows = [row("call/verdict", 100, line=line, settled=True, at_us=1, called={"open": True}) for line in "xyzwvutsrq"]
        rows += [row("mind/decision", 200, id=f"d-1-{n}", cause="line", cause_id=line, acts=[], quiet=why) for n, (line, why) in enumerate(zip("xyzw", ("model_empty", "model_empty", None, "unsaid")))]
        rows += [row("mind/decision", 200, id="d-1-8", cause="line", cause_id="v", acts=[{"actor": "body", "verb": "move"}], quiet="acted"),
                 row("mind/decision", 200, id="d-1-9", cause="line", cause_id="u", acts=[{"actor": "body", "verb": "move"}, {"actor": "light", "verb": "light"}], quiet="acted")]
        rows += [row("mind/decision", 200, id="d-1-10", cause="line", cause_id="t", also=["s"], acts=[], quiet="model_empty"), row("mind/decision", 200, id="d-1-11", cause="line", cause_id="r", also=["q"], acts=[])]
        rows += [row("voice/line", 310, text="so", answers="r", ask="d-1-11-s1")]
        rows += [row("voice/line", 300, text="so", ask="d-1-2-p1-s2")]
        (pathlib.Path(folder) / "bus.jsonl").write_text("\n".join(rows))
        (pathlib.Path(folder) / "journal.txt").write_text("pai-mind: line x: whole; first words none, the end 9 ms after it came; 0 acts; quiet was chosen\npai-mind: line y: whole; first words none, the end 9 ms after it came; 0 acts; no word came\n")
        _, _, _, decided, done = record(folder)
        assert decided == {"x": "model_empty", "y": "no word came", "z": None, "w": "unsaid", "v": "acted", "u": "acted", "t": "model_empty", "s": "model_empty", "r": None, "q": None} and done == {"z", "u", "r", "q"}, (decided, done)

    def play(kind, word, looked=0, unknown=0):
        return [(kind, f"{kind}-{n:02}", WORD if n < word else LOOKED if n < word + looked else UNKNOWN if n >= 10 - unknown else NOT) for n in range(10)]
    for kind, old, new, want in (("murmur", (6,), (3,), "HELD"), ("murmur", (6,), (6,), "MISSED"), ("murmur", (6,), (4, 2), "MISSED"), ("murmur", (3,), (0,), "NO VERDICT"), ("murmur", (6,), (3, 0, 3), "NO VERDICT"),
                                 ("greets", (10,), (10,), "HELD"), ("greets", (10,), (9, 1), "MISSED"), ("greets", (10,), (9,), "HELD"), ("greets", (10,), (6, 1, 3), "MISSED"), ("greets", (10,), (7, 0, 3), "NO VERDICT")):
        got = verdicts(play(kind, *old), play(kind, *new))
        assert got[0][1].startswith(want), (kind, old, new, got)
    print("ok")


def main(argv):
    if argv == ["--test"]:
        return test()
    if len(argv) == 3 and argv[0] == "--beside":
        plays = [read(folder) for folder in argv[1:]]
        if {name for _, name, _ in plays[0]} != {name for _, name, _ in plays[1]}:
            raise SystemExit("not the same cases in both")
        for name, play in zip(("without", "with"), plays):
            print(f"\n{name}\n")
            table(play)
        was = {name: end for _, name, end in plays[0]}
        print()
        for _, name, end in plays[1]:
            if was[name] != end:
                print(name, "·", was[name], "->", end)
        print()
        for kind, end in verdicts(*plays):
            print(kind, "·", end)
    elif len(argv) == 1 and not argv[0].startswith("-"):
        play = read(argv[0])
        for _, name, end in play:
            print(name, "·", end)
        print()
        table(play)
    else:
        raise SystemExit(__doc__)
    return None


if __name__ == "__main__":
    main(sys.argv[1:])
