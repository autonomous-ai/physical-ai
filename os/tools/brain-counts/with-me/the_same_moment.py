#!/usr/bin/env python3
"""A skill picked behind a sentence that was for somebody else: was it the moment, or how often it's asked? And does the hint still come, asked once as the others have stopped? (#13196, 30 December.)
Our Qwen, one question at a time, as the lamp asks it: the words of the day's record, thinking first, `reasoning_effort` low, temperature 0.3. Prints numbers and names of skills, never a word of anybody.

    the_same_moment.py --test
    … --keep FILE        what was named goes into FILE, skills and nothing else; --add FILE …  counts those of earlier runs in: a verdict wants thirty picks, and a day may have twenty
    the_same_moment.py RECORD --day 2026-12-29 --from 08:02 --to 18:00 --dry        what would be asked, and nothing is
    … --and RECORD 2026-12-30 08:02 13:11                                           one more stretch in the same verdict, as often as you like
    … --heads                                                                       the same of the picks behind a head that turned and the like; `left` is then the next question that anything else asks
    the_same_moment.py RECORD --day 2026-12-29 --from 08:02 --to 18:00              some 600 questions, half an hour; env: LAMP_SENSOR_RELAY_BASE, LAMP_SENSOR_RELAY_KEY, TALK

**Three groups, five times each** (Quiet 2):
- `picked`  the questions behind such a sentence that picked a skill. Taken because the dice fell so, they'll say yes less often in any case.
- `none`    for each the nearest before it behind such a sentence that was answered "none". Not one after it: there the lamp has just come with that hint, and says "none" for that
- `left`    for each picked the one question that would be left: as others have been silent for ten seconds, or with whatever else asks before. Its moment in the words of the last question of that talk, with the
            skills on offer as before the pick, and without the pick in what the lamp did. Where the picked one was the last of its talk, it is the same question, and its answers count for both

**Bars, set before any call** (Quiet 2, 15:00):
- yes in `picked` no more than one and a half times as often as in `none`, or a toss for each pick which of its two was which gives as much in one of twenty: THE THROWS. No pick of these is owed to anybody
- else THE MOMENT: then `left` says yes at least 8 times where `picked` does 10 times, or the piece isn't built
- a picked one that is a yes in four or five of five is shown by itself, with what `left` said: read by hand, and none of them may go
More than 1 in 20 without an answer: no verdict."""
import argparse, collections, datetime, json, pathlib, random, re, sys  # noqa: E401

sys.path.append(str(pathlib.Path(__file__).resolve().parents[1] / "every-skill"))
from with_me import ZONE, told, of, rows
import why_a_skill_again as W

LINE, HEADS, TIMES = "a line not for it", "a slight event", 5
GROUPS = ("picked", "none", "left")
Question = collections.namedtuple("Question", "at reasons how skill page moment")
MOST_RECENT = "The most recent of these was "


def named(answer, page):
    """The skill on offer that the answer names first, None for "none" or no name of theirs."""
    offered = re.findall(r"^- ([a-z0-9-]+): ", page, re.M)
    head = answer.strip().lower().lstrip("-*` ")
    return next((name for name in sorted(offered, key=len, reverse=True) if re.match(rf"{re.escape(name)}\b(?!-)", head)), None)


def questions(folder, since, until):
    parts, last, asked, out = {}, None, {}, []
    for row in rows(folder):
        facts, name = row.get("facts") or {}, row.get("id")
        if row.get("what") == "part":
            parts[row["is"]] = row["text"]
        elif row.get("what") == "asked" and facts.get("cause") == "skills":
            each = [told(one.get("content"), parts) for one in of(row, "words", "messages") or []]
            if len(each) < 2 or None in each:
                last = None
                continue
            this = (frozenset(re.findall(r"^- ([a-z0-9-]+): ", each[0], re.M)), *W.read(each[-1], row["at_ms"]))
            if last and since <= row["at_ms"] < until:
                asked[name] = (row["at_ms"], W.why(last, this), each[0], each[-1])
            last = this
        elif row.get("what") == "answered" and name in asked:
            at, reasons, page, moment = asked.pop(name)
            whole = facts.get("ended") == "whole"
            skill = named(of(row, "words", "text") or "", page) if whole else None
            out.append(Question(at, reasons, W.PICK if skill else W.NONE if whole else W.LET_GO, skill, page, moment))
    return sorted(out, key=lambda one: one.at)


def behind(one, by):
    """Asked by a line for somebody else, whatever head turned with it; or by heads alone."""
    return LINE in one.reasons and one.reasons <= W.SOFT if by == LINE else one.reasons == {HEADS}


def without(moment, skill, before):
    """`moment` without a word of `skill` in what is told, and with the line of `before` that says which was done last."""
    lines = [line for line in moment.split("\n") if not re.search(rf"(?<![\w-]){re.escape(skill)}(?![\w-])", line) and not line.startswith(MOST_RECENT)]
    recent = [line for line in before.split("\n") if line.startswith(MOST_RECENT)]
    return "\n".join(lines).rstrip("\n") + "".join(f"\n{line}" for line in recent) + "\n"


def left(all_, n, by=LINE):
    """The one question that would be left for the pick at `n`, None where it is the same."""
    last = n
    for m in range(n + 1, len(all_)):
        if by == LINE and all_[m].at - all_[last].at >= W.REST_MS:
            break
        last = m
        if not behind(all_[m], by):
            break
    if last == n:
        return None
    return all_[n].page, without(all_[last].moment, all_[n].skill, all_[n].moment)


def groups(all_, by=LINE):
    """[(skill, {group: (page, moment) or None})] for each pick behind such a line."""
    picked = [n for n, one in enumerate(all_) if behind(one, by) and one.how == W.PICK]
    free = [one for one in all_ if behind(one, by) and one.how == W.NONE]
    out = []
    for n in picked:
        near = max((one for one in free if one.at < all_[n].at), key=lambda one: one.at, default=None)
        if near:
            free.remove(near)
        out.append((all_[n].skill, {"picked": (all_[n].page, all_[n].moment), "none": near and (near.page, near.moment), "left": left(all_, n, by)}))
    return out


def by_a_toss(found):
    """Of a hundred tosses, for each pick, which of its two questions was the picked one: how many give a gap as large."""
    gaps = [sum(bool(one) for one in each["picked"]) - sum(bool(one) for one in each["none"]) for _, each in found if each["picked"] and each["none"]]
    draw, all_ = random.Random(1), sum(gaps)
    return sum(sum(draw.choice((gap, -gap)) for gap in gaps) >= all_ for _ in range(2_000)) / 20 if gaps else 100


def tell(found):
    """`found`: [(skill, {group: [skill named, "" for none, None for no answer] or None})]; `left` is None where it is the same question."""
    yes, whole, own, lost = collections.Counter(), collections.Counter(), collections.Counter(), 0
    for skill, each in found:
        for group in GROUPS:
            answers = each[group] if each[group] is not None else each["picked"] if group == "left" else []
            own[group] += answers.count(skill)
            lost += answers.count(None) if each[group] is not None else 0
            yes[group] += sum(bool(one) for one in answers)
            whole[group] += sum(one is not None for one in answers)
    share = {group: yes[group] / whole[group] if whole[group] else 0 for group in GROUPS}
    print("\n| | answers | names a skill | of 100 | the one that was picked |\n|---|---:|---:|---:|---:|")
    for group in GROUPS:
        print(f"| {group} | {whole[group]} | {yes[group]} | {100 * share[group]:.0f} | {own[group]} |")
    same = sum(each["left"] is None for _, each in found)
    print(f"\n{same} of {len(found)} picks were the last of their talk: `left` is the same question")
    print("\n| picks that are a yes in four or five of five | that same skill | what would be left: a yes | that same skill |\n|---|---:|---:|---:|")
    for skill, each in found:
        answers, rest = each["picked"], each["left"] if each["left"] is not None else each["picked"]
        if sum(bool(one) for one in answers) >= 4:
            print(f"| {skill} | {answers.count(skill)} of {len(answers)} | {sum(bool(one) for one in rest)} of {len(rest)} | {rest.count(skill)} |")
    if lost > (sum(whole.values()) + lost) / 20:
        return f"NO VERDICT: {lost} without an answer"
    if len(found) < W.FEW:
        return f"NO VERDICT: {len(found)} picks, fewer than {W.FEW}"
    toss = by_a_toss(found)
    print(f"\na toss which of the two was picked gives as much in {toss:.0f} of 100")
    if 2 * share["picked"] <= 3 * share["none"] or toss >= 5:
        return "THE THROWS: no pick of these is owed to anybody"
    held = 10 * share["left"] >= 8 * share["picked"]
    return "THE MOMENT, and one question " + ("HOLDS what many did; the table above by hand" if held else "MISSES it: not built")


def test():
    page = "skills:\n- sip-of-water: a hint. You last did it 2 h ago.\n- sip: x\n- stand-up: a hint\n"
    assert [named(one, page) for one in ("sip-of-water: now", "**sip**: so", "none", "Stand-up: yes", "nap: x")] == ["sip-of-water", "sip", None, "stand-up", None]
    moment = lambda *lines: "Now:\n" + "\n".join(lines) + "\n" + MOST_RECENT + "stand-up, 5 min ago.\n"
    soft, hard = {LINE}, {"event touch"}
    one = lambda at, how, reasons=soft, skill=None, text=("a",): Question(at, reasons, how, skill, page, moment(*text))
    all_ = [one(0, W.NONE, text=("first",)), one(3_000, W.PICK, skill="sip-of-water", text=("b",)),
            Question(8_000, soft, W.NONE, None, "other", "Now:\nc\n  - 2 s ago, your act: skill sip-of-water (picked)\n" + MOST_RECENT + "sip-of-water, 2 s ago.\n"),
            one(30_000, W.PICK, skill="stand-up"), one(60_000, W.PICK, skill="sip"), one(62_000, W.NONE, hard, text=("pat",)), one(64_000, W.NONE, text=("later",))]
    found = groups(all_)
    assert [skill for skill, _ in found] == ["sip-of-water", "stand-up", "sip"]
    # The talk's last moment, with the offer as it was and no trace of the pick; the last of its talk is itself; a pat takes it along.
    assert found[0][1]["left"] == (page, "Now:\nc\n" + MOST_RECENT + "stand-up, 5 min ago.\n"), found[0][1]["left"]
    assert found[1][1]["left"] is None and "pat" in found[2][1]["left"][1] and "later" not in found[2][1]["left"][1]
    # Behind a head the next question of any other kind is left, however late.
    head = {HEADS}
    turned = groups([one(0, W.NONE, head, text=("before",)), one(2_000, W.PICK, head, "sip"), one(4_000, W.NONE, head, text=("head",)), one(50_000, W.NONE, hard, text=("pat",)), one(51_000, W.PICK, soft | head, "sip")], HEADS)
    assert len(turned) == 1 and "pat" in turned[0][1]["left"][1] and "before" in turned[0][1]["none"][1]
    # Each "none" is taken once, and lies before its pick.
    assert found[0][1]["none"][1].startswith("Now:\nfirst") and found[1][1]["none"][1].startswith("Now:\nc") and found[2][1]["none"] is None
    assert groups([one(0, W.PICK, skill="sip"), one(3_000, W.NONE)])[0][1]["none"] is None
    def run(picked, none, rest, n=30, lost=0):
        five = lambda k: ["sip"] * k + [""] * (5 - k)
        out = [("sip", {"picked": five(picked), "none": five(none), "left": five(rest)}) for _ in range(n)]
        out[0][1]["none"] = ([None] * lost + out[0][1]["none"])[:5] if lost < 6 else [None] * lost
        return tell(out)
    assert run(3, 2, 0).startswith("THE THROWS") and run(4, 1, 4).startswith("THE MOMENT, and one question HOLDS")
    assert run(5, 1, 4).startswith("THE MOMENT, and one question HOLDS") and run(5, 1, 3).startswith("THE MOMENT, and one question MISSES") and run(1, 0, 1).startswith("THE MOMENT")
    # One yes in a hundred and fifty beside none is no moment.
    few = [("sip", {"picked": ["sip" if n == 0 else ""] + [""] * 4, "none": [""] * 5, "left": [""] * 5}) for n in range(30)]
    assert tell(few).startswith("THE THROWS")
    assert run(4, 1, 4, n=29).startswith("NO VERDICT") and run(4, 1, 4, lost=40).startswith("NO VERDICT")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("record", nargs="?")
    given.add_argument("--from", dest="begin", default="00:00")
    given.add_argument("--to", default="23:59")
    given.add_argument("--day", default=datetime.datetime.now(ZONE).strftime("%Y-%m-%d"))
    given.add_argument("--and", dest="more", nargs=4, action="append", default=[], metavar=("RECORD", "DAY", "FROM", "TO"))
    given.add_argument("--dry", action="store_true")
    given.add_argument("--heads", action="store_true")
    given.add_argument("--keep")
    given.add_argument("--add", nargs="*", default=[])
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        test()
        return print("OK")
    ms = lambda day, clock: int(datetime.datetime.strptime(f"{day} {clock}", "%Y-%m-%d %H:%M").replace(tzinfo=ZONE).timestamp() * 1000)
    found = []
    for record, day, begin, to in [(given.record, given.day, given.begin, given.to), *given.more]:
        found += (its := groups(questions(record, ms(day, begin), ms(day, to)), HEADS if given.heads else LINE))
        print(f"{day}, {begin} to {to}: {len(its)} picks")
    if not found:
        sys.exit("NOTHING READ: no pick behind such a line in that time")
    calls = TIMES * sum(one is not None for _, each in found for one in each.values())
    print(f"{len(found)} picks: " + " · ".join(f"{skill} {n}" for skill, n in collections.Counter(skill for skill, _ in found).most_common()) + f"; {calls} questions")
    if given.dry:
        return None
    import every_skill
    lane, said = every_skill.Lane(), [(skill, {group: None if one is None else [] for group, one in each.items()}) for skill, each in found]
    # Round by round, so that a server that slows down in between slows all three alike.
    for _ in range(TIMES):
        for (_, each), (_, answers) in zip(found, said):
            for group in GROUPS:
                if each[group] is not None:
                    page, moment = each[group]
                    answer = lane.ask([{"role": "system", "content": page}, {"role": "user", "content": moment}], thinks=True)
                    answers[group].append(None if answer is None else named(answer[0], page) or "")
        # After each round: a server that ends the run would take the whole of it along.
        if given.keep:
            pathlib.Path(given.keep).write_text(json.dumps(said))
    for name in given.add:
        said += [(skill, each) for skill, each in json.loads(pathlib.Path(name).read_text())]
    print(f"\n{len(said)} picks counted, {len(found)} of them asked now")
    print("\n" + tell(said))
    return print(dict(lane.used))


if __name__ == "__main__":
    main()
