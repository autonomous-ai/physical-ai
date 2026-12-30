#!/usr/bin/env python3
"""A line was taken for the lamp's and wasn't. Had the judge been told rightly who was there and who spoke, or was the fact wrong already? (Builder 4, #13196, 8219812427, row 6)

    python3 -B -I with_whom.py MARKS BUS...     MARKS: a line's id and `wrong` or `right` to a row, marked by hand. BUS: a file, or a day's folder with a file for each topic, packed or not
    python3 -B -I with_whom.py --test

Wanted of the bus: hearing/line, call/verdict, mind/decision, world/state. No model, no word and no name printed; a line stands by its last figures.

What the judge is told (`for_me.rs`, `Heard::of`), as it stood on the bus when the verdict was settled, against the best the lamp itself knew half a minute on:
  in view   the faces of the newest look alone (`signals.faces`). Held against the most that one look had in the half minute around the line: `right` · `fewer` · `none told, some there` · `shut`, or no look at all
  who       the face seen saying it, else the voice's number, else "somebody". Held against the last word on that line, its own or another line's `voices`: `right` · `nothing told, known later` · `another than later` · `never known`
  with whom only while a talk is open: is the line's voice or face that of the line the lamp had answered last? As it could be told then, against as it's known in the end: `right` · `couldn't be told` · `told wrongly` · `never known`
**A fact was wrong** where one of the three is anything but `right`, `never known` or `shut`; **never known** is a thing of its own: there a better ear or eye would be needed, and no better wording.

**Set before any run, on 30 Dec:** a fact was wrong in more than a third of the wrong lines, and in at least twice as large a share as in the right ones: the facts come first, and it says which. In at most one in six: it's the judge, with the
facts it has. Between, or fewer than thirty wrong lines found: neither. The right ones stand beside, or a fact that is as often wrong there would be taken for the cause.
*It can't say* who was really there: only what the lamp knew better itself. Two people of whom no look ever had both count as one here."""
import bisect
import collections
import os
import re
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "told_as_finished"))
import changed  # noqa: E402
import why_it_took_them  # noqa: E402

TOPICS = ("hearing/line", "call/verdict", "mind/decision", "world/state")
AROUND_MS, FACTS = 30_000, ("in view", "who", "with whom")
WRONG = {"fewer", "none told, some there", "nothing told, known later", "another than later", "couldn't be told", "told wrongly"}


def faces(world):
    """How many faces the newest look has; None where there is none, "shut" with the camera shut."""
    signals = world.get("signals") or {}
    if not signals.get("camera"):
        return "shut"
    look = signals.get("faces")
    return None if not look else len(look.get("faces") or [])


def who(body):
    """Who spoke, as the judge is told: a face before a voice."""
    if body.get("face"):
        return "face", str(body["face"])
    voice = (body.get("sound") or {}).get("voice")
    return None if voice is None else ("voice", voice)


def lay_out(bus):
    told, better, verdicts, answered, looks = collections.defaultdict(list), collections.defaultdict(list), {}, [], []
    for at, topic, body in sorted(bus, key=lambda row: row[0]):
        if topic == "hearing/line" and body.get("line"):
            told[body["line"]].append((at, who(body)))
            for one in body.get("voices") or []:
                better[one["of"]].append((at, None if one.get("voice") is None else ("voice", one["voice"])))
        elif topic == "call/verdict" and body.get("line") and body.get("settled") is True:
            verdicts.setdefault(body["line"], at)
        elif topic == "mind/decision" and body.get("cause") == "line" and body.get("said") is True and body.get("cause_id"):
            answered.append((at, body["cause_id"]))
        elif topic == "world/state":
            looks.append((at, faces(body), bool(body.get("conversation_open"))))
    return told, better, verdicts, answered, looks


def known(told, better, line, by=None):
    """Who said that line, by the last word on it until `by`. A line's own later telling counts, and what other lines put right."""
    each = sorted([one for one in told.get(line, []) + better.get(line, []) if by is None or one[0] <= by], key=lambda one: one[0])
    face = next((one for _, one in reversed(each) if one and one[0] == "face"), None)
    return face or (each[-1][1] if each else None)


def of_line(line, found):
    told, better, verdicts, answered, looks = found
    at = verdicts.get(line)
    if at is None or line not in told:
        return None
    times = [one[0] for one in looks]
    n = bisect.bisect_right(times, at) - 1
    now = looks[n] if n >= 0 and at - looks[n][0] <= 5_000 else (at, None, False)
    began = told[line][0][0]
    around = [many for when, many, _ in looks[bisect.bisect_left(times, began - AROUND_MS):bisect.bisect_right(times, at + AROUND_MS)] if isinstance(many, int)]
    most = max(around, default=None)
    view = "shut" if now[1] in (None, "shut") else "right" if most is None or now[1] >= most else "none told, some there" if now[1] == 0 else "fewer"

    then, last = known(told, better, line, at), known(told, better, line)
    said = "never known" if then is None and last is None else "nothing told, known later" if then is None else "right" if then == last or then[0] != (last or then)[0] else "another than later"

    talk = None
    before = [name for when, name in answered if when < at and name != line]
    if now[2] and before:
        # Beside a face only a face says that it's the same one, beside a number a number.
        same = lambda one, other: None if one is None or other is None or one[0] != other[0] else one == other  # noqa: E731
        first, end = same(then, known(told, better, before[-1], at)), same(last, known(told, better, before[-1]))
        talk = "never known" if first is None and end is None else "couldn't be told" if first is None else "right" if end is None or first == end else "told wrongly"
    return {"in view": view, "who": said, "with whom": talk}


def table(marks, found, out=print):
    rows = {mark: [] for mark in ("wrong", "right")}
    lost = collections.Counter()
    for line, mark in marks.items():
        one = of_line(line, found)
        rows[mark].append(one) if one else lost.update([mark])
    out(f"found: {len(rows['wrong'])} wrong and {len(rows['right'])} right ones; not in these records: {lost['wrong']} and {lost['right']}\n")
    out("| told of | how | wrong ones | right ones |\n|---|---|---:|---:|")
    for fact in FACTS:
        ways = {mark: collections.Counter(one[fact] or "no talk open" for one in rows[mark]) for mark in rows}
        for way in sorted(set(ways["wrong"]) | set(ways["right"]), key=lambda way: (way not in WRONG, -ways["wrong"][way])):
            out(f"| {fact} | {'**' + way + '**' if way in WRONG else way} | {ways['wrong'][way]} | {ways['right'][way]} |")
    off = {mark: [[fact for fact in FACTS if one[fact] in WRONG] for one in rows[mark]] for mark in rows}
    many = {mark: sum(bool(one) for one in off[mark]) for mark in off}
    never = {mark: sum(not bad and "never known" in one.values() for one, bad in zip(rows[mark], off[mark])) for mark in rows}
    share = {mark: many[mark] / len(rows[mark]) if rows[mark] else 0 for mark in rows}
    out(f"\na fact was wrong: {many['wrong']} of {len(rows['wrong'])} wrong ones, {many['right']} of {len(rows['right'])} right ones; none wrong, but one never known: {never['wrong']} and {never['right']}")
    each = collections.Counter(fact for one in off["wrong"] for fact in one)
    if len(rows["wrong"]) < 30:
        said = "too few to say"
    elif share["wrong"] > 1 / 3 and share["wrong"] >= 2 * share["right"]:
        said = f"the facts come first: {', '.join(f'{fact} {n}' for fact, n in each.most_common())}"
    else:
        said = "it's the judge, with the facts it has" if share["wrong"] <= 1 / 6 else "neither"
    out(f"**{said}**")
    return said


def marks_of(path):
    out = {}
    with open(path) as file:
        for row in file:
            if row.strip() and not row.startswith("#"):
                line, mark = re.split(r"[\s,;]+", row.strip())[:2]
                if mark not in ("wrong", "right"):
                    sys.exit(f"a mark is wrong or right, and not {mark!r}")
                out[line] = mark
    return out


def test():
    def world(at, many, talk=False, camera=True):
        return at, "world/state", {"conversation_open": talk, "signals": {"camera": camera, "faces": {"at_us": at * 1_000, "faces": [{}] * many}}}

    def line(at, name, voice=None, face=None, voices=()):
        return at, "hearing/line", {"line": name, "face": face, "sound": {"for_ms": 900, "voice": voice}, "voices": list(voices)}

    settled = lambda at, name: (at, "call/verdict", {"line": name, "settled": True})  # noqa: E731
    answer = lambda at, name: (at, "mind/decision", {"cause": "line", "cause_id": name, "said": True})  # noqa: E731
    say = lambda name, *rows: of_line(name, lay_out(rows))  # noqa: E731
    # One face told, two a moment before; none told and one behind it; the camera shut; as many as ever.
    for many, others, view in ((1, 2, "fewer"), (0, 1, "none told, some there"), (2, 1, "right")):
        assert say("a", world(9_000, others), world(20_000, many), line(20_000, "a"), settled(20_500, "a"))["in view"] == view
    assert say("a", world(20_000, 0, camera=False), line(20_000, "a"), settled(20_500, "a"))["in view"] == "shut"
    assert say("a", world(1_000, 2), world(60_000, 1), line(60_000, "a"), settled(60_500, "a"))["in view"] == "right", "a minute ago is no neighbour"
    # Whose voice: told and kept; known only behind the verdict; put right by a later line; nobody ever knew.
    base = [world(20_000, 1)]
    assert say("a", *base, line(20_000, "a", 4), settled(20_500, "a"))["who"] == "right"
    assert say("a", *base, line(20_000, "a"), settled(20_500, "a"), line(21_000, "a", 4))["who"] == "nothing told, known later"
    assert say("a", *base, line(20_000, "a", 4), settled(20_500, "a"), line(30_000, "b", 5, voices=[{"of": "a", "voice": 5}]))["who"] == "another than later"
    assert say("a", *base, line(20_000, "a"), settled(20_500, "a"))["who"] == "never known"
    # A face told and the same line's number learnt behind it are no contradiction.
    assert say("a", *base, line(20_000, "a", face="f1"), settled(20_500, "a"), line(21_000, "a", 4, face="f1"))["who"] == "right"
    # With whom it talks: another one, and told so; another one, and nobody could tell it; no talk open.
    talk = [line(10_000, "q", 4), settled(10_400, "q"), answer(11_000, "q"), world(20_000, 1, True)]
    assert say("a", *talk, line(20_000, "a", 5), settled(20_500, "a"))["with whom"] == "right"
    assert say("a", *talk, line(20_000, "a"), settled(20_500, "a"), line(21_000, "a", 5))["with whom"] == "couldn't be told"
    assert say("a", *talk, line(20_000, "a", 4), settled(20_500, "a"), line(30_000, "b", 5, voices=[{"of": "a", "voice": 5}]))["with whom"] == "told wrongly"
    assert say("a", *talk, line(20_000, "a"), settled(20_500, "a"))["with whom"] == "never known"
    assert say("a", *base, line(20_000, "a", 5), settled(20_500, "a"))["with whom"] is None and say("nowhere", *base) is None

    def many(wrong_off, right_off, wrong=36, right=12):
        rows, marks = [], {}
        for mark, n, off in (("wrong", wrong, wrong_off), ("right", right, right_off)):
            for k in range(n):
                at = (len(marks) + 1) * 100_000
                name = f"{mark}{k}"
                marks[name] = mark
                rows += [world(at - 5_000, 2), world(at, 1 if k < off else 2), line(at, name, 4), settled(at + 500, name)]
        return table(marks, lay_out(rows), lambda text: None)
    assert many(18, 2).startswith("the facts come first: in view 18") and many(18, 6) == "neither" and many(4, 1) == "it's the judge, with the facts it has"
    assert many(10, 1) == "neither" and many(20, 0, wrong=20) == "too few to say"
    told = []
    table({"secret-name-7": "wrong"}, lay_out([*base, line(20_000, "secret-name-7", 4), settled(20_500, "secret-name-7")]), told.append)
    assert "secret" not in " ".join(told)
    print("ok")


def main():
    if sys.argv[1:] == ["--test"]:
        return test()
    if len(sys.argv) < 3:
        sys.exit(__doc__)
    changed.WANTED = why_it_took_them.changed.WANTED = TOPICS
    marks = marks_of(sys.argv[1])
    rows, there = [], collections.Counter()
    for at, topic, body in why_it_took_them.rows(sys.argv[2:]):
        there[topic] += 1
        # A day of `world/state` whole fills the memory: what's wanted of it is little.
        if topic == "world/state":
            look = faces(body)
            body = {"conversation_open": body.get("conversation_open"), "signals": {"camera": look != "shut", **({} if look in (None, "shut") else {"faces": {"faces": [None] * look}})}}
        rows.append((at, topic, body))
    missing = [topic for topic in TOPICS if not there[topic]]
    if missing:
        sys.exit(f"NOT COUNTED, not in this record: {', '.join(missing)}")
    print("read: " + ", ".join(f"{topic} {there[topic]}" for topic in TOPICS))
    table(marks, lay_out(rows))


if __name__ == "__main__":
    main()
