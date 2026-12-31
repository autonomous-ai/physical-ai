#!/usr/bin/env python3
"""A lamp that thinks only when somebody needs it is no living thing (the product owner, 31 December, 15:47). So something new to it begins a thought, and what it knows already waits for the next. Of the thoughts that a look's find or a place had begun in an hour, which would
still begin, and what of its own would stay? By the lamp's own record; no model is asked, and no word of anybody's is printed.

    interested.py RECORD --from "2026-12-31 13:30" --to "2026-12-31 14:30" --bus FILE... [--each FILE]      body/joint_states; RECORD with as much of the day before it as there is
    interested.py --test

**What it's interested in,** each by a fact the lamp has:
- **somebody:** the look said that somebody came or left, or a face was noticed. Always.
- **a thing, new or gone, that it doesn't know:** the look's own word is `new` or `gone`, and no description or find of the day before it had such a thing. Known is one whose name, up to the first comma or little word (by, on, next to ...), stands whole in one of them, by its words: "a red cup" in "a desk with a red cup". *"A mug" after "a cup" is new to it: that errs to being interested.*
- **a place it hasn't been at today:** the head never stood within 10 % of a picture of it as it looked, by its joints (`Pose::moved`).
**Known, so it waits:** a thing that `moved` or `changed`, one that it had seen, a place that it had looked at. Whatever else had begun a thought still does.

**What stays of its own:** remarks (`talk`), moves (`look`, `body`, `act`, `skill`), and the rest (`light`, `note`, `search` ...), wished by the thoughts that still begin. *What a thought would have wished that has gathered it all instead nobody can say, so this is the least.*

**Bars, set before any run (31 December, 15:55, 8249322697 on #13331):** at least 9 of 10 of the remarks that thoughts begun by a find or a place had made. The moves are told beside them: half of them come by a place, and an hour has 81 where 12 are wanted (Quiet, 8249313917).
Under ten such remarks: no verdict.

**Run on 31 December: MISSED, 6 of 18 remarks at 13:30.** No thing was new to it in either hour, since one of 1,769 looks before always has the word: so "never seen here" can't be had from the looks' texts by the word."""
import collections, pathlib, re, sys  # noqa: E401

import what_it_sees as sees
import what_was_lost as lost
import whose_new_place as whose

MOVES, FEW, NEAR = {"look", "body", "act", "skill"}, 10, 0.10
KINDS = ("somebody", "a thing new to it", "a thing it knows", "moved or changed", "a place new to it", "a place it knows", "no find by its record")
STAYS = {"somebody", "a thing new to it", "a place new to it", "no find by its record"}
LITTLE = re.compile(r"(?i)\s*(?:[,;.(]| by | on | in | at | next to | beside | near | with | from | to | of | behind | under | over | now\b| that | which )")
SKIP = {"a", "an", "the", "some", "one", "two", "small", "large", "big", "new", "old", "another"}


def fields(answer):
    return {name.lower(): what.strip(' "*') for name, what in re.findall(r"(?m)^\W*(changed|thing|who|doing|seen|near)\W*:[ \t]*(.*)$", answer or "")}


def words(text):
    return [word for word in re.findall(r"\w+", text.lower()) if word not in SKIP]


def same(one, other):
    """As `same` in `pai-thought`'s seen.rs: the same word, or one the other's beginning, of three letters or more."""
    short, long = sorted((one, other), key=len)
    return one == other or len(short) >= 3 and long.startswith(short)


def the_find(answer):
    """(kind, the thing's own words) of a look over two pictures; None where it found nothing."""
    said = fields(answer)
    if not said.get("changed", "").lower().startswith("yes"):
        return None
    if re.match(r"(?i)\W*(came|left)\b", said.get("who", "")):
        return "somebody", []
    found = re.match(r"(?i)\W*(new|gone|moved|changed|lit|open|done)\b\W*(.*)", said.get("thing", ""))
    if not found:
        return None if re.match(r"(?i)\W*(no\b|none|nothing|$)", said.get("thing", "")) else ("moved or changed", words(said["thing"]))
    name = words(LITTLE.split(found[2], maxsplit=1)[0])
    return ("new or gone" if found[1].lower() in ("new", "gone") else "moved or changed"), name


def first_words(looks):
    """How often the looks over two pictures say each word of a thing that is different, as they write it first; `else` where it is none of ours."""
    said = [fields(look["text"]) for look in looks]
    things = [one["thing"] for one in said if one.get("changed", "").lower().startswith("yes") and not re.match(r"(?i)\W*(no\b|none|nothing|$)", one.get("thing", ""))]
    first = [re.match(r"(?i)\W*(new|gone|moved|changed|lit|open|done)\b", thing) for thing in things]
    # A word of ours that stands later on would be missed by `the_find`: told apart.
    later = sum(not one and bool(re.search(r"(?i)\b(new|gone)\b", thing)) for one, thing in zip(first, things))
    return collections.Counter(one[1].lower() if one else "else" for one in first), later


def is_known(name, before):
    return bool(name) and any(all(any(same(word, other) for other in text) for word in name) for text in before)


def why(thought, since, looks, times, poses):
    """Which of KINDS had begun it."""
    before = [look for look in looks if look["ended"] <= thought["at"]]
    if thought["new"] == "a place":
        its = [look for look in looks if look["new"] == "never seen" and thought["at"] - lost.LOOKED_MS <= look["taken"] <= thought["at"]]
        now = whose.pose_at(times, poses, its[-1]["taken"]) if its else None
        if now is None:
            return "no find by its record"
        been = [pose for pose in (whose.pose_at(times, poses, look["taken"]) for look in looks if look["taken"] < its[-1]["taken"]) if pose]
        return "a place it knows" if been and min(whose.moved(pose, now) for pose in been) < NEAR else "a place new to it"
    kinds = set()
    for n, look in enumerate(before):
        if look["ended"] <= since or not (found := the_find(look["text"])):
            continue
        kind, name = found
        if kind == "new or gone":
            told = [words(" ".join((said.get("seen", ""), said.get("thing", "")))) for said in (fields(other["text"]) for other in before[:n])]
            kind = "a thing it knows" if is_known(name, told) else "a thing new to it"
        kinds.add(kind)
    return next((kind for kind in KINDS if kind in kinds), "no find by its record")


def count(thoughts, looks, times, poses, inside):
    """[(the thought, what had begun it or None for all else, remarks, moves, the rest)]"""
    out, since = [], float("-inf")
    for one in thoughts:
        if inside(one["at"]):
            acts = lost.its_acts(one["text"])
            talks, moves = sum(kind == "talk" for kind, _ in acts), sum(kind in MOVES for kind, _ in acts)
            out.append((one, why(one, since, looks, times, poses) if one["new"] in ("a place", "looked") else None, talks, moves, len(acts) - talks - moves))
        since = one["at"]
    return out


def tell(rows):
    of = lambda its: (len(its), *(sum(row[n] for row in its) for n in (2, 3, 4)))  # noqa: E731
    print("| what had begun it | thoughts | remarks | moves | else | |\n|---|---:|---:|---:|---:|---|")
    for kind in KINDS:
        n, *own = of([row for row in rows if row[1] == kind])
        print(f"| {kind} | {n} | " + " | ".join(map(str, own)) + f" | {'begins one' if kind in STAYS else '**waits**'} |")
    print("| all else: an event, a line, a turn, its own time | " + " | ".join(map(str, of([row for row in rows if row[1] is None]))) + " | begins one |")
    found = [row for row in rows if row[1] is not None]
    still = [row for row in found if row[1] in STAYS]
    (all_, talks, moves, rest), (stay, said, moved, other) = of(found), of(still)
    print(f"\n{len(rows)} thoughts → **{len(rows) - all_ + stay}**; of the {all_} by a find or a place {stay} still begin")
    print(f"of what these wished stay: remarks {said} of {talks} · moves {moved} of {moves} · else {other} of {rest}")
    word = "no verdict, too few remarks" if talks < FEW else "HELD" if 10 * said >= 9 * talks else "MISSED"
    print(f"\n**remarks, 9 of 10 wanted: {word}**")
    return word, len(rows) - all_ + stay


def test():
    assert the_find("changed: yes\nthing: new, a small box, by the lamp\nwho: no") == ("new or gone", ["box"]) and the_find("changed: no\nthing: no") is None and the_find("changed: yes\nthing: no\nwho: left, somebody")[0] == "somebody"
    assert the_find("changed: yes\n**thing:** moved, the grey mouse, left\nwho: no") == ("moved or changed", ["grey", "mouse"]) and the_find("changed: yes\nthing: no\nwho: no\ndoing: types") is None
    assert is_known(["red", "cup"], [["desk", "red", "cups"]]) and not is_known(["mug"], [["red", "cup"]]) and not is_known(["red", "box"], [["red", "cup"], ["box"]]) and not is_known([], [["cup"]])
    look = lambda at, new, text, turned=0.0: ({"taken": at, "at": at, "ended": at + 1_000, "new": new, "text": text}, (at, {**dict.fromkeys(whose.NAMES, 0.0), "base_yaw": turned * whose.WIDE}))  # noqa: E731
    yes = "changed: yes\nthing: {}\nwho: {}\nseen: a desk"
    both = [look(1_000, "never seen", "seen: A desk with a red cup and a lamp."), look(10_000, "another", yes.format("gone, the red cup, from the desk", "no")), look(20_000, "another", yes.format("new, a parcel on the chair", "no")), look(30_000, "another", yes.format("moved, the parcel", "no")),
            look(40_000, "another", yes.format("moved, the chair", "came, a tall man")), look(50_000, "never seen", "seen: a wall", 0.07), look(60_000, "never seen", "seen: a window", 0.5), look(70_000, "another", yes.format("new, a parcel", "no"))]
    looks, (times, poses) = [one for one, _ in both], zip(*(pose for _, pose in both))
    thoughts = [{"at": at, "new": new, "text": f"actions:\n{does}"} for at, new, does in ((12_000, "looked", "- talk: x"), (22_000, "looked", "- talk: x\n- look: left"), (32_000, "looked", "- body: lean"), (42_000, "looked", "- talk: x"), (50_500, "a place", "- light: warm"), (60_500, "a place", "none"), (72_000, "looked", "none"), (80_000, "event", "- talk: x"))]
    rows = count(thoughts, looks, list(times), list(poses), lambda at: at > 0)
    assert [row[1] for row in rows] == ["a thing it knows", "a thing new to it", "moved or changed", "somebody", "a place it knows", "a place new to it", "a thing it knows", None], [row[1] for row in rows]
    assert tell(rows) == ("no verdict, too few remarks", 4)
    assert tell([row for row in rows if row[1] in STAYS] * 5)[0] == "HELD" and tell(rows * 5)[0] == "MISSED"
    assert first_words(looks) == ({"gone": 1, "new": 2, "moved": 2}, 0), first_words(looks)
    assert first_words([{"text": yes.format("a cup is gone", "no")}, {"text": "changed: yes\nthing: no"}]) == ({"else": 1}, 1)
    print("test: green")


def main():
    if sys.argv[1:] == ["--test"]:
        return test()
    if any(name not in sys.argv for name in ("--from", "--to", "--bus")) or sys.argv[1].startswith("-"):
        raise SystemExit(__doc__)
    since, until = sees.clock("--from", None), sees.clock("--to", None)
    files = sys.argv[sys.argv.index("--bus") + 1:]
    files = files[:next((n for n, one in enumerate(files) if one.startswith("--")), len(files))]
    thoughts, looks = lost.the_thoughts(sys.argv[1])
    _, times, poses = whose.read(files, set())
    if not times:
        raise SystemExit("NO RESULT: no reading of all five joints in these files")
    print(f"known by {sum(look['ended'] < since for look in looks)} looks before the hour, the first {(since - looks[0]['at']) / 3_600_000:.1f} h before it\n" if looks else "")
    rows = count(thoughts, looks, times, poses, lambda at: since <= at < until)
    if not rows:
        raise SystemExit("NO RESULT: not one whole thought in that time")
    said, later = first_words([look for look in looks if since <= look["at"] < until])
    print("of a thing that is different the hour's looks say first: " + (" · ".join(f"{word} {n}" for word, n in said.most_common()) or "nothing") + f"; new or gone only later in it: {later}\n")
    if "--each" in sys.argv:
        each = [f"{sees.datetime.datetime.fromtimestamp(one['at'] / 1000, sees.with_me.ZONE):%H:%M:%S}\t{kind}\t{'stays' if kind in STAYS else 'waits'}\t{act}: {what}" for one, kind, *_ in rows if kind for act, what in lost.its_acts(one["text"])]
        pathlib.Path(sys.argv[sys.argv.index("--each") + 1]).write_text("\n".join(each) + "\n", encoding="utf-8")
    tell(rows)


if __name__ == "__main__":
    main()
