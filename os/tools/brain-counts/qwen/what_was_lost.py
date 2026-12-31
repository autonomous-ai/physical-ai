#!/usr/bin/env python3
"""`ea54af3ce1` begins no thought for a place that the lamp's own act has turned its head to. "Fewer calls with zero loss" (the product owner, 31 December, 14:01): which thoughts of an hour would it have left out, and did one of them have something that no other had?

    what_was_lost.py RECORD --from "2026-12-31 13:30" --to "2026-12-31 14:30" --out FILE --bus FILE...      act/now act/progress
    what_was_lost.py ... --rule beside          the same of another rule, below; wants body/joint_states too
    what_was_lost.py --test

**Left out,** by the rule as the program has it: begun by "a place", whose picture was taken while an act of the thinking's or of a skill's had the head by `act/now`, or up to 10 s behind it; not one that somebody had asked for, nor one that turns it to somebody; and nothing else had begun a thought since that act ended.
One whose look can't be found is told apart, and counts as left out.

**Three things are told of these, and only the first is judged here:**
1. **Done:** an act of it, but for its own head and body, that no other thought within ten seconds wished as well: the same act by name; of a talk half of its words, those of three letters and fewer aside. *Beside it whether it was carried out by `act/progress`: a wish that was dropped was heard by nobody.*
2. **Only moved itself:** told, and not counted: to turn on is what the rule is there to end.
3. **Seen and understood:** no script can say it. FILE has each of them for a reader: what the thought saw and thought, what the small look at that very picture said, *which is asked with the rule as well and told with the next thought*, and what every other thought within ten seconds and the next one saw. **It has what people said and did: it stays beside the record, and only the reader's number goes to anybody.**

**`--rule beside`,** a rule nobody has built: of what the first one leaves, the thoughts whose picture lies 5 to 10 % beside a place it had looked at within ten minutes. *This morning 11 of 14 (`whose_new_place.py`).* The older picture would be laid under the newer, the look be asked what is new, and a thought begin if something is.
So here a yes says that the look has to find just this, and no call says yet whether it does.

**The bar, set before any run (the PM and Quiet 2, 31 December, 14:10): 0 done, and 0 seen or understood by the reader.** One is too many."""
import collections, json, pathlib, re, sys, tempfile  # noqa: E401

import what_it_sees as sees
import whose_new_place as whose
from what_it_sees import with_me
from whose_new_place import real_talk

BESIDE_MS, BEHIND_MS, SILENT_MS, LOOKED_MS = 10_000, 10_000, 3_000, 5_000
HEAD, AT_SOMEBODY = {"look", "body", "act"}, {"aim_user", "look", "look_at_face"}


def its_acts(text):
    """[(kind, what)] of an answer's `actions:`."""
    part = re.split(r"(?mi)^actions:", text or "")[-1] if re.search(r"(?mi)^actions:", text or "") else ""
    return [(kind.lower(), what.strip()) for kind, what in re.findall(r"(?m)^\s*-\s*([a-z_ ]+?)\s*:\s*(.*)$", part)]


def alike(one, other):
    if one[0] != other[0]:
        return False
    if one[0] != "talk":
        return one[1].lower() == other[1].lower()
    mine, theirs = ({word for word in re.findall(r"\w+", what.lower()) if len(word) > 3} for what in (one[1], other[1]))
    return bool(mine) and 2 * len(mine & theirs) >= len(mine) or one[1].lower() == other[1].lower()


def held(files):
    """([[from, until, still held at the end]] of the lamp's own acts with the head, {ask: how it ended})"""
    real_talk.WANTED = ("act/now", "act/progress")
    spans, ends, now, last = [], {}, None, None
    for at, topic, body in sorted((row for name in files for row in real_talk.rows(name)), key=lambda row: row[0]):
        if topic == "act/progress":
            if body.get("status") in ("done", "failed", "stopped"):
                ends[body.get("id")] = body["status"]
            continue
        one = (body.get("head") or {}).get("now") or {}
        own = one.get("from") in ("thought", "skill") and not one.get("asked_by") and (one.get("what") or "") not in AT_SOMEBODY
        ask = one.get("id") if own else None
        # Said each second: what isn't said any more has no head.
        if now is not None and (ask != now or at - last > SILENT_MS):
            spans[-1][1] = min(at, last + SILENT_MS)
            now = None
        if ask is not None and now is None:
            spans.append([at, None])
            now = ask
        last = at
    if now is not None:
        spans[-1][1] = last
    return spans, ends


def the_thoughts(folder):
    """([{at, ended, new, text, id}] of each whole first round, [(when the picture was taken, none beside it, what it said)] of the looks)"""
    asked, thoughts, looks = {}, [], []
    for row in with_me.rows(folder):
        facts, words, key = row.get("facts") or {}, row.get("words") or {}, row.get("id")
        if row.get("by") != "stream" or str(key).endswith("-face"):
            continue
        if row.get("what") == "asked" and facts.get("round") in (1, None):
            taken = row["at_ms"] - (row["at_us"] - max(facts["pictures"])) / 1_000 if facts.get("pictures") and isinstance(row.get("at_us"), int) else row["at_ms"]
            asked[key] = {"at": row["at_ms"], "taken": taken, "new": facts.get("new"), "cause": facts.get("cause"), "id": key}
        elif row.get("what") == "answered" and key in asked and facts.get("round") in (1, None):
            one = asked.pop(key)
            one.update(ended=row["at_ms"], text=words.get("text") or "")
            if one["cause"] == "look":
                looks.append(one)
            # Whether a skill fits is asked in the same record and is no thought: with its answers 389 were counted at 13:30 of 31 December, and there were 207.
            elif facts.get("ended") == "whole" and one["cause"] in ("clock", "change"):
                thoughts.append(one)
    return sorted(thoughts, key=lambda one: one["at"]), sorted(looks, key=lambda one: one["at"])


def left_out(thoughts, looks, spans):
    """[(the thought, its look or None)]"""
    out = []
    for one in thoughts:
        if one["new"] != "a place":
            continue
        its = [look for look in looks if look["new"] == "never seen" and one["at"] - LOOKED_MS <= look["taken"] <= one["at"]]
        look = its[-1] if its else None
        taken = look["taken"] if look else one["taken"]
        # A thought that something else began ends what had ended before it.
        since = max((other["at"] for other in thoughts if other["at"] < one["at"] and other["new"] not in ("a place", "a look")), default=float("-inf"))
        if any(began <= taken <= until + BEHIND_MS and until > since for began, until in spans):
            out.append((one, look))
    return out



def beside(thoughts, looks, spans, files):
    """The same, for the rule that nobody has built."""
    _, times, poses = whose.read(files, set())
    gone, out = {one["id"] for one, _ in left_out(thoughts, looks, spans)}, []
    for one in thoughts:
        its = [look for look in looks if look["new"] == "never seen" and one["at"] - LOOKED_MS <= look["taken"] <= one["at"]]
        if one["new"] != "a place" or one["id"] in gone or not its:
            continue
        now = whose.pose_at(times, poses, its[-1]["taken"])
        known = [pose for pose in (whose.pose_at(times, poses, look["taken"]) for look in looks if its[-1]["taken"] - whose.KNOWN_MS <= look["taken"] < its[-1]["taken"]) if pose]
        if now and known and 0.05 <= min(whose.moved(pose, now) for pose in known) < 0.10:
            out.append((one, its[-1]))
    return out


def judge(out, thoughts, ends):
    """[(the thought, its look, [(act, was it carried out)] that nobody else had, whether it only moved)]"""
    found = []
    for one, look in out:
        near = [other for other in thoughts if other is not one and abs(other["at"] - one["at"]) <= BESIDE_MS]
        theirs = [act for other in near for act in its_acts(other["text"])]
        mine = its_acts(one["text"])
        lost = [(act, ends.get(f"{one['id']}-{n}", "not told")) for n, act in enumerate(mine) if act[0] not in HEAD and not any(alike(act, other) for other in theirs)]
        found.append((one, look, lost, bool(mine) and all(kind in HEAD for kind, _ in mine)))
    return found


def for_a_reader(found, thoughts):
    lines = []
    for n, (one, look, lost, _) in enumerate(found, 1):
        near = [other for other in thoughts if other is not one and abs(other["at"] - one["at"]) <= BESIDE_MS]
        behind = next((other for other in thoughts if other["at"] > one["at"] and other not in near), None)
        lines += [f"\n######## {n} of {len(found)}   NEW: yes / no\n---- LEFT OUT\n{one['text']}\n---- THE SMALL LOOK AT IT, ASKED ALL THE SAME\n{look['text'] if look else 'not found'}"]
        lines += [f"---- ANOTHER, {(other['at'] - one['at']) / 1_000:+.0f} s\n{other['text']}" for other in near + ([behind] if behind else [])]
    return "\n".join(lines) + "\n"


def tell(found, whole, places):
    acts = [(act[0], how) for _, _, lost, _ in found for act, how in lost]
    print(f"{whole} whole thoughts, {places} of them begun by \"a place\"; **left out by the rule: {len(found)}**\n\n| of these | |\n|---|---:|")
    print(f"| whose look wasn't found | {sum(look is None for _, look, *_ in found)} |\n| only moved itself, or wished nothing | {sum(only or not its_acts(one['text']) for one, _, _, only in found)} |")
    print(f"| **wished something that no other thought within 10 s did** | **{sum(bool(lost) for _, _, lost, _ in found)}** |\n| of these carried out | {sum(any(how == 'done' for _, how in lost) for _, _, lost, _ in found)} |")
    print("\nThese wishes: " + (" · ".join(f"{kind}, {how} {n}" for (kind, how), n in collections.Counter(acts).most_common()) or "none"))
    word = "NO RESULT: nothing left out" if not found else "NOT ZERO" if acts else "0 done; what was seen the reader says"
    print(f"\n**{word}**")
    return word


def test():
    rows, bus = [], []

    def thought(second, new, does, saw="a desk", name=None):
        name = name or f"r-{second}"
        rows.extend([{"by": "stream", "id": name, "what": "asked", "at_ms": second * 1_000, "at_us": second * 1_000_000, "facts": {"cause": "clock", "round": 1, "new": new, "pictures": [second * 1_000_000]}}, {"by": "stream", "id": name, "what": "answered", "at_ms": second * 1_000 + 2_000, "facts": {"ended": "whole", "round": 1}, "words": {"text": f"seeing: {saw}\nactions:\n{does}"}}])

    def look(second, new="never seen", says="seen: a shelf"):
        rows.extend([{"by": "stream", "id": f"r-{second}-look", "what": "asked", "at_ms": second * 1_000 + 100, "at_us": second * 1_000_000 + 100_000, "facts": {"cause": "look", "new": new, "pictures": [second * 1_000_000]}}, {"by": "stream", "id": f"r-{second}-look", "what": "answered", "at_ms": second * 1_000 + 1_500, "facts": {"ended": "whole"}, "words": {"text": says}}])

    def has(since, until, ask="k-1", **more):
        for second in range(since, until + 1):
            bus.append((second, "act/now", {"head": {"now": {"id": ask, "from": "skill", "what": "drawn", **more} if second < until else None, "waiting": []}}))
    # 1: a skill moves it, its place is left out, and what it wished nobody else did. 2: the same, and the next thought says the same. 3: somebody had asked for the move. 4: a turn to somebody. 5: long behind.
    has(98, 103), look(101), thought(102, "a place", "- talk: Is that a red box over there?\n- look: left")
    has(198, 203), look(209), thought(210, "a place", "- talk: Is that a red box over there?"), thought(216, "line", "- talk: What is that red box over there")
    has(298, 303, asked_by="l-1"), look(301), thought(302, "a place", "- light: warm")
    has(398, 403, what="look_at_face"), look(401), thought(402, "a place", "- light: warm")
    has(498, 503), look(515), thought(516, "a place", "- light: warm")
    # 6: something else began one since. 7: still held for long, and only moves. 8: a light that was carried out.
    has(598, 603), thought(605, "event", "none"), look(607), thought(608, "a place", "- light: warm")
    has(698, 760), look(755), thought(756, "a place", "- body: lean\n- look: desk")
    has(898, 903), look(904), thought(905, "a place", "- light: warm")
    bus.append((907, "act/progress", {"id": "r-905-0", "status": "done", "what": "light.warm"}))
    with tempfile.TemporaryDirectory() as folder:
        pathlib.Path(folder, "day.1.jsonl").write_text("\n".join(map(json.dumps, rows)))
        file = pathlib.Path(folder, "bus.jsonl")
        file.write_text("\n".join(json.dumps({"t": topic, "at": at * 1_000, "b": body}) for at, topic, body in sorted(bus, key=lambda row: row[0])))
        thoughts, looks = the_thoughts(folder)
        spans, ends = held([str(file)])
        # The head stood a little beside where it had looked at 401 s as it looked at 515, and nowhere near it at 301.
        turned = {101: 9, 209: 8, 301: 7, 401: 0, 515: 0.07, 607: 5, 755: 4, 904: 3}
        file.write_text(file.read_text() + "\n" + "\n".join(json.dumps({"t": "body/joint_states", "at": at * 1_000, "b": {"name": list(whose.NAMES), "position": [by * whose.WIDE, 0, 0, 0, 0]}}) for at, by in turned.items()))
        assert [one["at"] // 1_000 for one, _ in beside(thoughts, looks, spans, [str(file)])] == [516]
    out = left_out(thoughts, looks, spans)
    assert [one["at"] // 1_000 for one, _ in out] == [102, 210, 756, 905], [one["at"] for one, _ in out]
    found = judge(out, thoughts, ends)
    assert [[(act[0], how) for act, how in lost] for _, _, lost, _ in found] == [[("talk", "not told")], [], [], [("light", "done")]] and [only for *_, only in found] == [False, False, True, False]
    assert tell(found, len(thoughts), 8) == "NOT ZERO" and tell(found[1:3], 9, 8).startswith("0 done") and tell([], 9, 8).startswith("NO RESULT")
    text = for_a_reader(found, thoughts)
    assert text.count("########") == 8 // 2 and text.count("seen: a shelf") == 4 and "+6 s" in text
    assert alike(("light", "Warm"), ("light", "warm")) and not alike(("light", "warm"), ("mood", "warm")) and not alike(("talk", "Good morning, Ann"), ("talk", "What's that over there?"))
    print("test: green")


def main():
    if sys.argv[1:] == ["--test"]:
        return test()
    if any(name not in sys.argv for name in ("--from", "--to", "--out", "--bus")) or sys.argv[1].startswith("-"):
        raise SystemExit(__doc__)
    since, until = sees.clock("--from", None), sees.clock("--to", None)
    thoughts, looks = the_thoughts(sys.argv[1])
    rule = sys.argv[sys.argv.index("--rule") + 1] if "--rule" in sys.argv else "own"
    files = sys.argv[sys.argv.index("--bus") + 1:]
    files = files[:next((n for n, one in enumerate(files) if one.startswith("--")), len(files))]
    if rule not in ("own", "beside"):
        raise SystemExit(f"no such rule: {rule}")
    spans, ends = held(files)
    if not spans:
        raise SystemExit("NO RESULT: no act of its own with the head on act/now")
    inside = [one for one in thoughts if since <= one["at"] < until]
    print(f"The rule: {rule}")
    found = [one for one in judge(left_out(thoughts, looks, spans) if rule == "own" else beside(thoughts, looks, spans, files), thoughts, ends) if since <= one[0]["at"] < until]
    pathlib.Path(sys.argv[sys.argv.index("--out") + 1]).write_text(for_a_reader(found, thoughts), encoding="utf-8")
    tell(found, len(inside), sum(one["new"] == "a place" for one in inside))


if __name__ == "__main__":
    main()
