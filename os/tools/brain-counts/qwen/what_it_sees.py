#!/usr/bin/env python3
"""Does the thinking see people who have left, and does it think the same again? Counted in a day's record; no model is asked.

    what_it_sees.py RECORD [--from "2026-12-28 22:27"] [--to "2026-12-28 23:24"]     # RECORD: the folder with `day.*.jsonl`, packed or plain
    what_it_sees.py --test

Prints numbers alone, never a word, and writes nothing.

**Somebody who isn't there:** the thoughts asked while `world/state` had nobody in view and nobody here. Its own `the people:` line says whether it saw somebody all the same.
By what could have told it so: how long ago a face was last in view, whether an older picture went with the moment, and whether the words it was given of what it saw before name somebody.
The world can miss somebody who sits with their back to it, so the first rows are the ones to compare with each other, not to read alone.
In an hour whose pictures show an empty room (`--from`, `--to`) nobody is missed: there each one is plainly wrong.

**How soon:** from the ask to the whole answer, by how many pictures went with it.

**The same again:** a thought (`thought:`) most of whose words stood in one of the last ten minutes. By whether it is asked what it wants to do (its temperature hangs on that), by what began it, by whether anything was new, and by whether the note it was given says the same already."""
import collections
import contextlib
import io
import pathlib
import re
import sys
import tempfile
import json
import datetime

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1] / "with-me"))
import with_me  # noqa: E402

PERSON = re.compile(r"\b(someone|somebody|person|people|they|them|their|man|woman|men|women|colleague|visitor|one|two|three|both|several|face|faces|hand|hands)\b", re.I)
# Left out of PERSON until 30 Dec (Brain Loop, 8197937529). It has rows of its own, so that the older prints stay comparable.
OTHERS = re.compile(r"(?<!\bno )\bothers?\b", re.I)
NOBODY = re.compile(r"\b(no one|nobody|no people|no person|none|nothing|empty|not here|gone|(?:has|have|had|just|they) left|alone)\b", re.I)
SMALL = set("a an the and or but of to in on at is are was were be it its i my me you your that this there with for as so not no do does did will would could can if what who where why how still just now".split())
TEN_MIN = 600_000


def field(text, name):
    """What a record says under a label, read as the program reads it (`record.rs`, `labelled`): a bullet, a number, bold and capitals are no other label. Before 29 Dec, 23:00, such a thought was left out as one with too few words."""
    for line in text.splitlines():
        label, colon, rest = re.sub(r"^[.)]*", "", line.strip().lstrip("-*#0123456789")).strip().partition(":")
        if colon and re.sub(r"[_-]", " ", label.strip().strip("*").lower()) == name:
            return rest.strip().strip("*").strip()
    return ""


def somebody(words):
    return bool(PERSON.search(words)) and not NOBODY.search(words)


def bag(words):
    return frozenset(re.findall(r"[a-z']+", words.lower())) - SMALL


def alike(one, other):
    return bool(one and other) and len(one & other) >= 0.6 * len(one | other)


def clock(name, other):
    return moment_of(sys.argv[sys.argv.index(name) + 1] if name in sys.argv else other)


def moment_of(text):
    """A time of the lamp's clock in ms, to the minute or, as a change of builds is told, to the second."""
    form = "%Y-%m-%d %H:%M:%S" if text.count(":") == 2 else "%Y-%m-%d %H:%M"
    return datetime.datetime.strptime(text, form).replace(tzinfo=with_me.ZONE).timestamp() * 1_000


def thoughts(folder, since, until):
    return (one for one, _ in thoughts_and_why(folder, since, until))


def thoughts_and_why(folder, since, until):
    """Each whole thought with what it waited for, by the lamp's own word (`new`), None in a build that has none. By its name and not by when: other questions are asked in the same millisecond, and some thoughts come to nothing (Arena, 8234512100 on #13270)."""
    parts, facts, asked = {}, {}, {}
    for row in with_me.rows(folder):
        what, name = row.get("what"), row.get("id")
        if what == "part":
            parts[row["is"]] = row["text"]
        elif row.get("by") != "stream":
            continue
        elif what == "facts":
            facts[name] = with_me.of(row, "words", "world") or {}
        # A step is begun by the clock or by a change. The questions beside the steps (`stream.rs`, `given`: does a skill fit, `skills`, and `once`) stand in the same record and are no thoughts: until 29 Dec, 23:58, they were counted as
        # some, 105 of 1,474 in a morning's hour, and looked like thoughts with nothing in them.
        elif what == "asked" and row["facts"].get("round") == 1 and row["facts"].get("cause") in ("clock", "change"):
            said = [with_me.told(one.get("content"), parts) or "" for one in with_me.of(row, "words", "messages") or []]
            asked[name] = (row["at_ms"], row["facts"].get("cause"), said[-1] if said else "", said[-2] if len(said) > 1 else "", row["facts"].get("new"))
        elif what == "answered" and name in asked:
            at, cause, moment, before, why = asked.pop(name)
            world, text = facts.pop(name, None), with_me.of(row, "words", "text") or ""
            # By the record's own word and not by the text: a refused answer has text too, and ten of them made 63 new of 100 into 73 of 110 (Arena, 29 Dec, 22:27).
            if world is not None and (row.get("facts") or {}).get("ended") == "whole" and since <= at < until:
                yield (at, cause, moment, before, world, text, row["at_ms"] - at), why


def since_face(world):
    ms = with_me.of(world, "seen", "face_ms_ago")
    if not isinstance(ms, (int, float)):
        return "a minute or more ago, or never"
    return "under 10 s ago" if ms < 10_000 else "10 to 60 s ago" if ms < 60_000 else "a minute or more ago, or never"


def count(found):
    left, again, late, took, lately, short = collections.Counter(), collections.Counter(), collections.deque(), [], collections.deque(), collections.Counter()
    for at, cause, moment, before, world, text, ms in found:
        shown = re.search(r"(Two|\d+) pictures from your camera are attached|Your camera's last (\d+) pictures|Your camera's newest picture", moment)
        pictures = 0 if not shown else 2 if shown[1] == "Two" else int(shown[1] or shown[2] or 1)
        took.append((ms, pictures))
        there = (world.get("people_in_view") or 0) > 0 or with_me.of(world, "here", "someone") is not False
        people = field(text, "the people")
        saw = somebody(people)
        left["somebody there" if there else "nobody there", "of"] += 1
        left["somebody there" if there else "nobody there", "saw"] += saw
        wider = f"{'somebody' if there else 'nobody'} there, and \"others\" is somebody too"
        left[wider, "of"] += 1
        left[wider, "saw"] += saw or bool(OTHERS.search(people)) and not NOBODY.search(people)
        if not there:
            told = re.search(r'^What you saw [^"\n]*: "([^"\n]*)"', moment, re.M)
            pictures = "no picture" if "No picture from your camera" in moment else "an older picture too" if "the one of" in moment else "the newest alone"
            asked = "only thinks" if "You have weighed all that came" in moment else "is asked"
            heard = "a line heard in it" if "Heard since the last moment:" in moment else "nothing heard in it"
            talk = "in a talk, or somebody just spoke to it" if world.get("conversation_open") or "Somebody is turned to you or talking with you now." in moment or "They are talking with you, and your voice" in moment else "in no talk"
            for row in (f"nobody there: it {asked}, {talk}", f"nobody there: it {asked}", f"nobody there: it {asked}, {heard}", f"a face was in view {since_face(world)}", f"with it went: {pictures}", f"its own words before: {'none' if not told else 'somebody' if somebody(told[1]) else 'nobody named'}",
                        f"{pictures}, and its words before: {'none' if not told else 'somebody' if somebody(told[1]) else 'nobody named'}"):
                left[row, "of"] += 1
                left[row, "saw"] += saw
        words = bag(field(text, "thought"))
        while late and at - late[0][0] > TEN_MIN:
            late.popleft()
        while lately and at - lately[0][0] > TEN_MIN:
            lately.popleft()
        if len(words) < 2:
            plain = field(text, "thought").lower()
            short["no thought line in it" if not plain else "a short one, word for word as in the last ten minutes" if any(plain == past for _, past in lately) else "a short one, not said in the last ten minutes"] += 1
            lately.append((at, plain))
            continue
        note = re.search(r'Your notes from your last step: "([^"]*)"', before + "\n" + moment)
        same = [past for past in late if alike(words, past[1])]
        quiet = "nothing else new" if "only the picture is new" in moment or "Nothing new since" in moment else "something new"
        kind = "it only thinks, so 1.0 since 7757a014c1" if "You have weighed all that came" in moment else "it is asked what it wants, so 0.3"
        for row in ("all", kind, f"begun by {'the clock' if cause == 'clock' else 'something that happened'}", quiet, f"its note says {'the same already' if note and len(words & bag(note[1])) >= 0.5 * len(words) else 'something else, or nothing'}"):
            again[row, "of"] += 1
            again[row, "same"] += bool(same)
            again[row, "last"] += bool(late) and alike(words, late[-1][1])
            again[row, "five"] += len(same) >= 5
            again[row, "word"] += any(field(text, "thought").lower() == past[2] for past in late)
        late.append((at, words, field(text, "thought").lower()))
    again.update({("left out", name): n for name, n in short.items()})
    return left, again, sorted(took)


def tell(left, again, took):
    share = lambda n, of: f"{n} of {of} ({100 * n / max(of, 1):.0f} of 100)"
    print("| pictures with it | thoughts | the whole answer, ms, in the middle | nine in ten | within 2 s |\n|---|---:|---:|---:|---:|")
    for some in ["all", *sorted({pictures for _, pictures in took})]:
        its = [ms for ms, pictures in took if some in ("all", pictures)]
        if its:
            print(f"| {some} | {len(its)} | {its[len(its) // 2]} | {its[len(its) * 9 // 10]} | {share(sum(ms <= 2_000 for ms in its), len(its))} |")
    print()
    print("| the world has | it says somebody is there |\n|---|---:|")
    names = [row for row, what in left if what == "of"]
    for row in ["somebody there", "nobody there"] + sorted(name for name in names if name not in ("somebody there", "nobody there")):
        print(f"| {row} | {share(left[row, 'saw'], left[row, 'of'])} |")
    whole, same = again["all", "of"], again["all", "same"]
    print(f"\n**new: {whole - same} of {whole}{f', {100 * (whole - same) / whole:.0f} of 100' if whole else ''}** (whole thoughts, asked or not, against the last ten minutes; {len(took) - whole} more had too few words to be held against any)")
    # What the ones left out could change: all of them new, or none.
    if len(took) > whole:
        print("left out: " + " · ".join(f"{name[1]} {n}" for name, n in sorted(again.items()) if name[0] == "left out") + f" · so between {100 * (whole - same) / len(took):.0f} and {100 * (len(took) - same) / len(took):.0f} of 100, whatever they were")
    print("\n| its thoughts | the same as one in the last 10 min | as the one right before | as five or more | word for word |\n|---|---:|---:|---:|---:|")
    for row in [name for name, what in again if what == "of"]:
        print(f"| {row} | " + " | ".join(share(again[row, what], again[row, "of"]) for what in ("same", "last", "five", "word")) + " |")


def test():
    ask = {"by": "stream", "at_ms": 1_000}
    rows, says = [], (("one, at the desk", "is that a red cup"), ("no one here", "the red cup, is that new"), ("one, sitting there", "what a grey sky outside"))
    for n, (people, thought) in enumerate(says):
        base = {**ask, "id": f"s-{n}", "at_ms": 1_000 + n * 3_000}
        rows += [{**base, "what": "facts", "words": {"world": {"people_in_view": 0, "here": {"someone": False}, "seen": {"face_ms_ago": 5_000}}}},
                 {**base, "what": "asked", "facts": {"round": 1, "cause": "clock"}, "words": {"messages": [{"role": "user", "content": 'At ten:\nYour notes from your last step: "a red cup"'},
                  {"role": "user", "content": [{"type": "text", "text": 'Two pictures from your camera are attached: the one of 9 s ago, then the newest.\nWhat you saw in the first: "a person"\nNothing heard or happened since your last step; only the picture is new.'}]}]}},
                 {**base, "what": "answered", "facts": {"ended": "whole"}, "words": {"text": f"seeing: x\nthe people: {people}\nthought: {thought}\nactions: none"}}]
    with tempfile.TemporaryDirectory() as folder:
        pathlib.Path(folder, "day.1.jsonl").write_text("\n".join(map(json.dumps, rows)))
        left, again, took = count(thoughts(folder, 0, 10**13))
    assert (left["nobody there", "of"], left["nobody there", "saw"]) == (3, 2), left
    assert left["nobody there: it is asked, nothing heard in it", "of"] == left["nobody there: it is asked, in no talk", "of"] == 3, left
    assert left["an older picture too, and its words before: somebody", "saw"] == 2, left
    assert (again["all", "of"], again["all", "same"]) == (3, 1), again
    assert alike(bag("the cup is red and big"), bag("a big red cup")) and not alike(bag("a cup"), bag("a sky"))
    assert again["its note says the same already", "of"] == 2, again
    assert len(took) == 3 and again["it is asked what it wants, so 0.3", "of"] == 3 and again["all", "word"] == 0, (took, again)
    assert {pictures for _, pictures in took} == {2}, took
    out = io.StringIO()
    with contextlib.redirect_stdout(out):
        tell(left, again, took)
    assert "**new: 2 of 3, 67 of 100**" in out.getvalue(), out.getvalue()
    for text in ("thought: a red cup", "Thought: a red cup", "**thought:** a red cup", "- thought: a red cup", "**Thought: a red cup**", "6. thought: a red cup", "seeing: x\nTHOUGHT : a red cup"):
        assert field(text, "thought") == "a red cup", (text, field(text, "thought"))
    assert field("The people: one", "the people") == "one" and field("a thought: x", "thought") == field("actions: none", "thought") == ""
    # Refused and failed answers are no thoughts, whatever their text; one that's whole is, however it writes its heads.
    for cause, many in (("skills", 3), ("once", 3), ("change", 4)):
        more = [{**row, "id": "s-9-fits", "at_ms": 20_000} for row in rows[-3:]]
        more[1] = {**more[1], "facts": {"round": 1, "cause": cause}}
        with tempfile.TemporaryDirectory() as folder:
            pathlib.Path(folder, "day.1.jsonl").write_text("\n".join(map(json.dumps, rows + more)))
            assert len(count(thoughts(folder, 0, 10**13))[2]) == many, cause
    for ended, text, many in (("refused", "thought: a wholly other idea\nactions: none", 3), ("failed", "", 3), ("whole", "thought: a wholly other idea\nActions: none", 4)):
        more = [{**row, "id": "s-9", "at_ms": 20_000} for row in rows[-3:]]
        more[-1] = {**more[-1], "facts": {"ended": ended}, "words": {"text": text}}
        with tempfile.TemporaryDirectory() as folder:
            pathlib.Path(folder, "day.1.jsonl").write_text("\n".join(map(json.dumps, rows + more)))
            assert count(thoughts(folder, 0, 10**13))[1]["all", "of"] == many, ended
    # "Others" is counted beside the old rows, never in them; who has left or isn't there is nobody in both.
    for people, wider in (("others, working behind it", 2), ("the others have left", 1), ("no others", 1), ("nobody", 1)):
        more = [{**row, "id": "s-9", "at_ms": 20_000} for row in rows[-3:]]
        more[-1] = {**more[-1], "words": {"text": f"the people: {people}\nthought: a wholly other idea\nactions: none"}}
        with tempfile.TemporaryDirectory() as folder:
            pathlib.Path(folder, "day.1.jsonl").write_text("\n".join(map(json.dumps, rows + more)))
            left = count(thoughts(folder, 0, 10**13))[0]
        base = left["nobody there", "saw"]
        assert (left['nobody there, and "others" is somebody too', "saw"] - base, left["nobody there", "of"], base) == (wider - 1, 4, 2), (people, left)
    more = []
    for n, text in enumerate(("thought: hm\nactions: none", "thought: Hm\nactions: none", "actions: none")):
        more += [{**row, "id": f"t-{n}", "at_ms": 30_000 + n * 1_000} for row in rows[-3:]]
        more[-1] = {**more[-1], "words": {"text": text}}
    with tempfile.TemporaryDirectory() as folder:
        pathlib.Path(folder, "day.1.jsonl").write_text("\n".join(map(json.dumps, rows + more)))
        its = count(thoughts(folder, 0, 10**13))
    out = io.StringIO()
    with contextlib.redirect_stdout(out):
        tell(*its)
    assert "**new: 2 of 3, 67 of 100**" in out.getvalue() and "no thought line in it 1" in out.getvalue() and "word for word as in the last ten minutes 1" in out.getvalue() and "between 33 and 83 of 100" in out.getvalue(), out.getvalue()
    tell(*its)
    print("ok")


if __name__ == "__main__":
    if "--test" in sys.argv:
        test()
    else:
        tell(*count(thoughts(sys.argv[1], clock("--from", "2026-01-01 00:00"), clock("--to", "2099-01-01 00:00"))))
