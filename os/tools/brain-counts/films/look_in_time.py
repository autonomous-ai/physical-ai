#!/usr/bin/env python3
"""The films with a sheet on the virtual lamp: does a look see each thing that happens, how soon, and how many looks does that take? No model: what a look finds is told by the sheet.

    look_in_time.py answers FILM_NAME SHEET.csv OUT.jsonl     the answers for `film.py make`: behind each moment one look that finds it
    look_in_time.py read PLAYED [PLAYED ...] [--json OUT]     what `run-scene.py made-film` left of each play
    look_in_time.py --test

**`until` means two things in the sheets:** a thing is put down by then, and whoever came can be seen until then. Whoever left is away until the next one comes.
**A moment is seen** by the first look whose newest picture was taken once the thing was done, or the person there or gone, and whose older picture, if it had one, was taken before it began.
A look at a place without an older picture sees it only as something that stands there, and is counted apart (`no picture before`). One that comes when they can't be seen any more, or the opposite has happened meanwhile, saw nothing (`too late`).
**Late** is from `from` to that picture. *It can't say whether our Qwen would name what the two pictures show, nor how sharp a lamp's own lens is.*"""
import base64, csv, glob, json, os, re, sys, tempfile  # noqa: E401

KINDS = ("came", "left", "new", "gone", "moved", "changed", "unseen")
AGAINST = {"came": "left", "left": "came", "new": "gone", "gone": "new"}
STEP = "You think all day in short steps"
FIRST, AGAIN = "this picture is what you see now. Write down", "the one you last wrote down"
WITHIN = (5, 10.4)
UNIT = {"s": 1, "min": 60, "h": 3600}


def moments(rows):
    told = [{"from": float(row["from"]), "until": float(row["until"]) if (row.get("until") or "").strip() else float(row["from"]), "kind": row["kind"].strip(), "what": row["what"].strip()} for row in rows if (row.get("kind") or "").strip() in KINDS]
    return sorted(told, key=lambda one: one["from"])


def answers(name, told):
    """`at` is the second from which a look can find it. The first look writes down the room."""
    out = [{"film": name, "at": 0.0, "came": 1.0, "by": "look", "text": "seen: a room"}]
    at = lambda one: one["from"] if one["kind"] in ("came", "left", "unseen") else one["until"]  # noqa: E731
    for second in sorted({at(one) for one in told}):
        # A look says all that is another by then, in one answer.
        its = [one for one in told if at(one) == second]
        who = [{"came": "came, somebody", "left": "left, somebody", "unseen": f"came, {one['what']}"}[one["kind"]] for one in its if one["kind"] in ("came", "left", "unseen")]
        things = [f"{one['kind']}, {one['what']}" for one in its if one["kind"] not in ("came", "left", "unseen")]
        text = f"changed: yes\nthing: {'; '.join(things) or 'no'}\nwho: {'; '.join(who) or 'no'}\ndoing: no\nseen: {'; '.join(one['what'] for one in its)}"
        out.append({"film": name, "at": second, "came": second + 1, "by": "look", "text": text})
        # What it finds is looked at once more, and a no would take it back.
        out.append({**out[-1], "when": "The older one was taken"})
    return out


def text_of(content):
    return content if isinstance(content, str) else "\n".join(part.get("text", "") for part in content if part.get("type") == "text")


def looks(rows, film_s, begun_us):
    """Of each look: when its newest picture was taken and its older one, in the film's own seconds."""
    found = []
    for row in rows:
        page = "\n".join(text_of(message.get("content") or "") for message in row["body"]["messages"])
        if FIRST not in page and AGAIN not in page:
            continue
        at = (row["scene_us"] - begun_us) / 1e6 - film_s
        ago = [float(n) * UNIT[unit] for n, unit in re.findall(r"taken (\d+(?:\.\d+)?) (s|min|h) ago", page)]
        # Several in one question have their seconds from the older one on.
        ago = ago or [float(n) for n in re.findall(r"and (\d+) s, the one you see now", page)]
        found.append({"at": at, "older": at - max(ago) if AGAIN in page and ago else None, "again": AGAIN in page})
    return found


def seen(told, found):
    out = []
    for n, one in enumerate(told):
        ends = next((other["from"] for other in told[n + 1:] if other["kind"] == AGAINST.get(one["kind"])), None)
        done = one["until"]
        if one["kind"] in ("came", "left"):
            done = one["from"]
            if one["kind"] == "came" and one["until"] > one["from"]:
                ends = one["until"]
        look = next((look for look in found if look["at"] >= done), None)
        if look is None:
            out.append({**one, "how": "never", "late": None})
        elif ends is not None and look["at"] > ends:
            out.append({**one, "how": "too late", "late": look["at"] - one["from"]})
        else:
            out.append({**one, "how": "seen" if look["again"] else "no picture before", "late": look["at"] - one["from"]})
    return out


def thoughts(rows, film_s, begun_us, words):
    """When each thought's question went out, in the film's own seconds, and whether it tells of `words`."""
    pages = (("\n".join(text_of(message.get("content") or "") for message in row["body"]["messages"]), row) for row in rows)
    return [((row["scene_us"] - begun_us) / 1e6 - film_s, words in page) for page, row in pages if STEP in page and FIRST not in page and AGAIN not in page]


def told_things(rows, film_s, begun_us, told):
    """Of each thing: how long behind it a thought's question first tells of it, by the sheet's words."""
    out = []
    for one in told:
        if one["kind"] in KINDS[2:6]:
            at = next((at for at, tells in thoughts(rows, film_s, begun_us, one["what"]) if tells and at >= one["from"]), None)
            out.append((one["what"], None if at is None else round(at - one["from"], 1)))
    return out


def read(played):
    with open(os.path.join(played, "cases.json"), encoding="utf-8") as file:
        case = json.load(file)["cases"][0]
    with open(os.path.join(played, "brain", "thought.asked.jsonl"), encoding="utf-8") as file:
        rows = [row for row in map(json.loads, filter(str.strip, file)) if row.get("scene_us")]
    if not rows:
        sys.exit(f"{played}: nothing was asked")
    word = lambda second: "" if second is None else str(second)  # noqa: E731
    told = moments([{**one, "from": word(one["from"]), "until": word(one["until"])} for one in case["moments"]])
    # The scene's clock stands anywhere as the play begins; the first question goes out with the film's first picture, as in `film.py`'s `asks`.
    found = looks(rows, case["film_from_s"], rows[0]["scene_us"])
    for one in case["moments"]:
        if one["kind"] == "unseen":
            asked = thoughts(rows, case["film_from_s"], rows[0]["scene_us"], one["words"][0])
            of = next((at for at, tells in asked if tells and at >= one["from"]), None)
            print(f"{case['film']}: " + ("no thought is told of them" if of is None else f"a thought is told of them {of - one['from']:.1f} s behind their coming") + f"; {len(asked)} thoughts in all, {sum(at >= one['from'] for at, _ in asked)} behind it")
    for what, late in told_things(rows, case["film_from_s"], rows[0]["scene_us"], told) if case["film"].startswith(("other", "away", "soon", "still")) else []:
        print(f"{case['film']}: {what}: " + ("NOT told to a thought" if late is None else f"told to a thought {late} s behind it"))
    return case["film"], told, found


def table(all_of):
    held = [one for _, told, found in all_of for one in seen(told, found)]
    lines = ["| | moments | seen | no picture before | too late | never | within 5 s | within 10.4 s | the middle, s |", "|---|---:|---:|---:|---:|---:|---:|---:|---:|"]
    for name, kinds in (("somebody comes", ("came",)), ("somebody leaves", ("left",)), ("a thing", KINDS[2:6]), ("somebody no sense knows of", ("unseen",))):
        its = [one for one in held if one["kind"] in kinds]
        late = sorted(one["late"] for one in its if one["how"] in ("seen", "no picture before"))
        count = lambda how: sum(one["how"] == how for one in its)  # noqa: E731
        lines.append(f"| {name} | {len(its)} | {count('seen')} | {count('no picture before')} | {count('too late')} | {count('never')} | " + " | ".join(str(sum(one <= s for one in late)) for s in WITHIN) + f" | {late[len(late) // 2]:.1f} |" if late else f"| {name} | {len(its)} | 0 | 0 | {count('too late')} | {count('never')} | 0 | 0 | |")
    lines = [line for line in lines if not line.startswith("| somebody no sense knows of | 0 |")]
    n, first = sum(len(found) for _, _, found in all_of), sum(not one["again"] for _, _, found in all_of for one in found)
    return lines + ["", f"{len(all_of)} plays, {n} looks, {first} of them without an older picture"]


def test():
    told = moments([{"from": "2", "until": "4", "kind": "new", "what": "a cup"}, {"from": "9", "until": "", "kind": "came", "what": "one"}, {"from": "11", "until": "", "kind": "left", "what": "one"}, {"from": "30", "until": "", "kind": "came", "what": "two"}, {"from": "1", "until": "", "kind": "smiles", "what": ""}])
    assert [one["kind"] for one in told] == ["new", "came", "left", "came"]
    found = [{"at": 0.0, "older": None, "again": False}, {"at": 3.0, "older": 0, "again": True}, {"at": 6.0, "older": 3, "again": True}, {"at": 14.0, "older": 6, "again": True}]
    assert [(one["how"], one["late"]) for one in seen(told, found)] == [("seen", 4.0), ("too late", 5.0), ("seen", 3.0), ("never", None)], seen(told, found)
    by = lambda until, at: seen(moments([{"from": "8.5", "until": until, "kind": "came", "what": "one"}]), [{"at": at, "older": 0, "again": True}])[0]["how"]  # noqa: E731
    assert by("27.5", 9.5) == "seen" and by("9", 9.5) == "too late" and by("", 40.0) == "seen"
    its = answers("a", told)
    assert its[0]["text"] == "seen: a room" and its[1]["at"] == 4 and "thing: new, a cup" in its[1]["text"] and its[2]["when"] and "who: came, somebody" in its[3]["text"]
    both = answers("a", moments([{"from": "9", "until": "", "kind": "came", "what": "one"}, {"from": "9", "until": "", "kind": "new", "what": "a cup"}]))
    assert len(both) == 3 and "thing: new, a cup\nwho: came, somebody" in both[1]["text"], both
    page = lambda words: {"body": {"messages": [{"content": [{"type": "text", "text": words}]}]}}  # noqa: E731
    two = looks([{"scene_us": 25_000_000, **page(AGAIN + " taken 7 s ago, taken 0 s ago")}, {"scene_us": 26_000_000, **page("else")}, {"scene_us": 21_000_000, **page(FIRST)}], 20, 0)
    assert two == [{"at": 5.0, "older": -2.0, "again": True}, {"at": 1.0, "older": None, "again": False}], two
    assert looks([{"scene_us": 190_000_000, **page(AGAIN + " taken 2 min ago, taken 0 s ago")}], 20, 0)[0]["older"] == 50
    assert thoughts([{"scene_us": 25_000_000, **page(STEP + " in green")}, {"scene_us": 26_000_000, **page(STEP)}, {"scene_us": 27_000_000, **page(FIRST)}], 20, 0, "in green") == [(5.0, True), (6.0, False)]
    twice = answers("a", moments([{"from": "90", "until": "", "kind": "unseen", "what": "one"}]))[1:]
    assert [one.get("when") for one in twice] == [None, "The older one was taken"] and "who: came, one" in twice[1]["text"]
    assert table([("a", told, found)])[2].startswith("| somebody comes | 2 | 0 | 0 | 1 | 1 |"), table([("a", told, found)])
    print("ok")


if __name__ == "__main__":
    asked = sys.argv[1:]
    if asked == ["--test"]:
        test()
    elif asked[:1] == ["answers"] and len(asked) == 4:
        with open(asked[2], newline="", encoding="utf-8-sig") as file:
            its = answers(asked[1], moments(list(csv.DictReader(file))))
        with open(asked[3], "w", encoding="utf-8") as out:
            out.writelines(json.dumps(one, ensure_ascii=False) + "\n" for one in its)
    elif asked[:1] == ["read"] and len(asked) > 1:
        out = asked[asked.index("--json") + 1] if "--json" in asked else None
        plays = [read(one) for one in asked[1:] if one not in ("--json", out)]
        print("\n".join(table(plays)))
        if out:
            with open(out, "w", encoding="utf-8") as file:
                json.dump([{"film": name, "looks": found, "moments": seen(told, found)} for name, told, found in plays], file)
    else:
        sys.exit(__doc__)
