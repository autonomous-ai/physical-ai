#!/usr/bin/env python3
"""Our server skips what is the same from the first letter on as in the question before. "Does a skill fit?" had the skills in front, which change with the moment, so the whole day behind them was read anew in 74 of 159
(the PM on #13331, 8244522375). With the job first, then the day, then now, and what's on offer last: how much is the same, does it name the same skills, and does it need to think first?

    python3 -B what_never_changes_first.py RECORD --day YYYY-MM-DD --from HH:MM --to HH:MM --check       how much is the same from the first letter on; no model, no key
    KEY=… python3 -B what_never_changes_first.py RECORD --day … --from … --to …                          the picks, by our Qwen, one at a time; URL and MODEL as with `with_me.py`
    KEY=… python3 -B what_never_changes_first.py RECORD --day … --from … --to … --kept                   each question once in its order, a single token as the answer: what the server says it had kept, and the time
    python3 -B what_never_changes_first.py --test

RECORD: the folder with `day.*.jsonl`. **They are people's words. They go to the thinking's own model, as they did that day, and nowhere else: this prints numbers and the names of skills.**

**The ways**
- `whole`: word for word as the lamp asked.
- `order`: the same pieces as this checkout's `fits.md` and `fits.rs` have them: job, memory's page, day, now, skills, and "the most recent of these" behind them. *Nine words are new: "they stand at the end" and "Your skills:".*
- `quick`: `order`, and it answers without thinking first.
- `short` (`--check` alone): `order` with the day cut to its last two minutes and what was said (`said` of `a_shorter_skill_question.py`). A day that loses its older end is another one each time.

**The moments:** those that brought a skill, at most eight of one skill, spread evenly (24 of the 25 in the hour of 9:45 were stuffy air), four times each way, and forty-eight others spread evenly, once each, asked in turns.

**Bars, set on 31 December, 12:05, before any run.** `--check`: `order` has at least 80 of 100 letters the same as the question before (the PM's).
The picks, for `order` and for `quick`, each held against `whole`:
1. of the times `whole` names the lamp's own pick, it does at least 8 for each 10;
2. no moment is lost: none where `whole` names that skill at least 3 times of 4 and it never does;
3. among the others it names a skill at most 2 times in 48 oftener.
Under 15 hits of `whole` there is no verdict on the first."""
import argparse, collections, datetime, json, os, pathlib, re, sys, tempfile, time, urllib.error  # noqa: E401

import a_shorter_skill_question as shorter
import with_me
from with_me import ZONE, of, rows, told

WAYS = ("whole", "order", "quick")
ROOM = {"quick": "none"}
OF_ONE = 8
PROMPT = (with_me.LAMP / "thought/fits.md").read_text(encoding="utf-8").strip()
LIST = "\n\nYour skills:\n"
NEWEST = re.compile(r"^The most recent of these was .*\n?", re.M)


def ordered(parts, day=None):
    """The same question with what never changes first: [the job and the page, the day, now and the skills]."""
    system, page, older, now = parts
    list_ = system.partition(":\n")[2].partition("\n\nYou are told")[0]
    newest = NEWEST.search(now)
    now = NEWEST.sub("", now, count=1)
    job = PROMPT.partition(LIST)[0]
    # [`shorter.cut`] takes the empty line before "Now:" for its own.
    moment = ((older + "\n" if older else "") if day is None else day) + now.rstrip("\n") + "\n" + LIST[1:] + list_ + "\n" + (newest[0] if newest else "")
    return [{"role": "system", "content": job + ("\n\n" + page if page else "")}, {"role": "user", "content": moment}]


def ask(one, way):
    if way == "whole":
        return one["messages"]
    if way == "short":
        kept = shorter.near(one["parts"][2], one["at"], True)
        return ordered(one["parts"], "Your day so far, oldest first:\n" + "\n".join(kept) + "\n\n" if kept else "")
    return ordered(one["parts"])


def asked(folder, since, until):
    """Every first question on skills in its order, answered or not: the server has read each. And how many weren't built as we know."""
    parts, out, strange = {}, [], 0
    for row in rows(folder):
        if row.get("what") == "part":
            parts[row["is"]] = row["text"]
        facts = row.get("facts") or {}
        if row.get("what") == "asked" and facts.get("cause") == "skills" and facts.get("round", 1) == 1 and since <= row["at_ms"] < until:
            messages = [{"role": one.get("role"), "content": told(one.get("content"), parts)} for one in of(row, "words", "messages") or []]
            pieces = shorter.cut([one["content"] for one in messages]) if len(messages) == 2 and all(one["content"] for one in messages) else None
            if pieces:
                out.append({"at": row["at_ms"], "messages": messages, "parts": pieces})
            strange += not pieces
    return sorted(out, key=lambda one: one["at"]), strange


def same(old, new):
    """How many letters are the same from the first on, message by message until one differs."""
    much = 0
    for one, two in zip(old, new):
        alike = len(os.path.commonprefix([one["content"], two["content"]]))
        much += alike
        if alike < len(two["content"]) or alike < len(one["content"]):
            break
    return much


def check(found):
    print("| way | letters, each | the same as in the one before, of 100 | a quarter of them have at most | broken in the first text |\n|---|---:|---:|---:|---:|")
    out = {}
    for way in ("whole", "order", "short"):
        each = [ask(one, way) for one in found]
        size = [sum(len(one["content"]) for one in messages) for messages in each]
        alike = [same(old, new) for old, new in zip(each, each[1:])]
        shares = sorted(100 * much / most for much, most in zip(alike, size[1:]))
        out[way] = 100 * sum(alike) / max(1, sum(size[1:]))
        first = sum(old[0] != new[0] for old, new in zip(each, each[1:]))
        print(f"| `{way}` | {sum(size) // len(size)} | {out[way]:.0f} | {shares[len(shares) // 4] if shares else 0:.0f} | {first} of {len(alike)} |")
    print(f"\n- `order`: at least 80 of 100 {'HELD' if out['order'] >= 80 else 'missed'}")
    return out


def refused(why, late):
    print(f"call failed: {type(why).__name__} {getattr(why, 'code', '')}", flush=True)
    if late > 1 or isinstance(why, urllib.error.HTTPError) and why.code < 500:
        return True
    time.sleep(60)
    return False


FAILS = (urllib.error.URLError, TimeoutError, ValueError, KeyError)


def kept(found):
    print("| way | asked | tokens, each | of 100 kept by the server | seconds, the middle one |\n|---|---:|---:|---:|---:|")
    for way in ("whole", "order"):
        late, each = 0, []
        for one in found:
            try:
                each.append(shorter.call(ask(one, way), most=1)[1:])
                late = 0
            except FAILS as why:
                late += 1
                if refused(why, late):
                    sys.exit("ended: it was refused, or two failed in a row")
        # The first has none before it.
        tokens, had = sum(one[0] for one in each[1:]), sum(one[1] for one in each[1:])
        took = sorted(one[2] for one in each[1:])
        print(f"| `{way}` | {len(each)} | {tokens / max(1, len(each) - 1):.0f} | {100 * had / max(1, tokens):.0f} | {took[len(took) // 2] if took else 0:.2f} |", flush=True)


def verdict(sums, hits):
    print("\n| way | seconds, each | the lamp's own pick named again | another skill there | a skill among the others |\n|---|---:|---:|---:|---:|")
    for way in WAYS:
        print(f"| `{way}` | {sums[way, 'took'] / max(1, sums[way, 'calls']):.2f} | {sums[way, 'hit']} of {sums[way, 'at a pick']} | {sums[way, 'else']} | {sums[way, 'named']} of {sums[way, 'at none']} |")
    print("\n| the lamp's pick, moment by moment | " + " | ".join(f"`{way}`" for way in WAYS) + " |\n|---|" + "---:|" * len(WAYS))
    moments = sorted({(skill, n) for _, skill, n in hits})
    for skill, n in moments:
        print(f"| {skill} | " + " | ".join(str(hits[way, skill, n]) for way in WAYS) + " |")
    print()
    held, share = {}, lambda way, what, among: sums[way, what] / max(1, sums[way, among])
    say = {True: "HELD", False: "missed", None: "says nothing"}
    for way in WAYS[1:]:
        often = None if sums["whole", "hit"] < shorter.FEW else 10 * share(way, "hit", "at a pick") >= 8 * share("whole", "hit", "at a pick")
        lost = sum(hits[("whole",) + one] >= 3 and not hits[(way,) + one] for one in moments)
        calm = share(way, "named", "at none") - share("whole", "named", "at none") <= 2 / shorter.OTHERS + 1e-9
        held[way] = (often, not lost, calm)
        print(f"- `{way}`: the pick 8 of 10 as often {say[often]} · no moment lost {say[not lost]} ({lost}) · not oftener among the others {say[calm]}")
    return held


def add(sums, hits, one, n, way, name, took):
    sums[way, "calls"] += 1
    sums[way, "took"] += took
    if one["pick"]:
        sums[way, "at a pick"] += 1
        sums[way, "hit"] += name == one["pick"]
        sums[way, "else"] += bool(name) and name != one["pick"]
        hits[way, one["pick"], n] += name == one["pick"]
    else:
        sums[way, "at none"] += 1
        sums[way, "named"] += bool(name)


def few_of_each(found):
    each = collections.defaultdict(list)
    for one in found:
        if one["pick"]:
            each[one["pick"]].append(one)
    return [one for skill in sorted(each) for one in shorter.spread(each[skill], OF_ONE)]


def count(found):
    picks = few_of_each(found)
    others = shorter.spread([one for one in found if not one["pick"]], shorter.OTHERS)
    jobs = [(n, one) for n, one in enumerate(picks) for _ in range(shorter.TIMES)] + [(-1, one) for one in others]
    # Mixed, so that no kind of moment is asked in one go.
    jobs = [jobs[n] for start in range(7) for n in range(start, len(jobs), 7)]
    print(f"\n{len(picks)} moments with a pick, {shorter.TIMES} times each way; {len(others)} others, once each: {len(jobs) * len(WAYS)} calls\n", flush=True)
    sums, hits, late = collections.Counter(), collections.Counter(), 0
    for at, (n, one) in enumerate(jobs):
        for turn in range(len(WAYS)):
            way = WAYS[(turn + at) % len(WAYS)]
            try:
                text, _, _, took = shorter.call(ask(one, way), ROOM.get(way, "low"))
                late = 0
            except FAILS as why:
                late += 1
                if refused(why, late):
                    verdict(sums, hits)
                    sys.exit("ended: it was refused, or two failed in a row")
                continue
            add(sums, hits, one, n, way, shorter.named(text, one["offered"]), took)
        if at % 40 == 39:
            print(f"{at + 1} of {len(jobs)}", flush=True)
    return verdict(sums, hits)


def test():
    # As the lamp asked until 31 December, whatever this checkout's text says.
    job = PROMPT.partition(LIST)[0].replace(": they stand at the end.\n\n", ":\nLISTED\n\n")
    assert "LISTED" in job
    row_, day = [], "Your day so far, oldest first:\nAt 9:40 on Thursday 31 December 2026:\n  - came\n"
    at = int(datetime.datetime(2026, 12, 31, 9, 47, 5, tzinfo=ZONE).timestamp() * 1000)
    now = "\nNow:\nIt is 9:4%d on Thursday 31 December 2026.\nIt is quiet.\nThe most recent of these was stand-up, 5 min ago.\n"
    for n, (skills, more) in enumerate((("- stand-up: a break\n- sip-of-water: a sip", ""), ("- sip-of-water: a sip", "At 9:46 on Thursday 31 December 2026:\n  - sat down\n"))):
        messages = [{"role": "system", "content": job.replace("LISTED", skills) + "\n\nTheir page: tea."}, {"role": "user", "content": day + more + now % (6 + n)}]
        row_.append({"what": "asked", "id": f"r-{n}-fits", "at_ms": at + n, "facts": {"cause": "skills", "round": 1}, "words": {"messages": messages}})
    row_.append({"what": "asked", "id": "x-fits", "at_ms": at, "facts": {"cause": "skills", "round": 1}, "words": {"messages": [{"role": "system", "content": "Else."}, {"role": "user", "content": now % 1}]}})
    with tempfile.TemporaryDirectory() as folder:
        pathlib.Path(folder, "day.1.jsonl").write_text("\n".join(map(json.dumps, row_)))
        found, strange = asked(folder, 0, float("inf"))
    assert len(found) == 2 and strange == 1
    new = ask(found[0], "order")
    assert new[0]["content"] == PROMPT.partition(LIST)[0] + "\n\nTheir page: tea."
    assert new[1]["content"] == day + "\nNow:\nIt is 9:46 on Thursday 31 December 2026.\nIt is quiet.\n" + LIST[1:] + "- stand-up: a break\n- sip-of-water: a sip\nThe most recent of these was stand-up, 5 min ago.\n", new[1]["content"]
    # Not a word is lost or new but those nine.
    words = lambda messages: collections.Counter(re.findall(r"\S+", " ".join(one["content"] for one in messages)))
    assert sum((words(new) - words(found[0]["messages"])).values()) <= 9 and sum((words(found[0]["messages"]) - words(new)).values()) <= 1
    much = check(found)
    assert much["order"] > much["whole"], much
    assert same([{"content": "ab"}, {"content": "cd"}], [{"content": "ab"}, {"content": "ce"}]) == 3 and same([{"content": "ab"}, {"content": "c"}], [{"content": "abc"}, {"content": "c"}]) == 2
    many = [{"pick": skill, "n": n} for n in range(24) for skill in ("stuffy-air", None)] + [{"pick": "stretch", "n": 0}]
    assert collections.Counter(one["pick"] for one in few_of_each(many)) == {"stuffy-air": OF_ONE, "stretch": 1}
    sums, hits = collections.Counter(), collections.Counter()
    for way, right, wrong in (("whole", 4, 1), ("order", 4, 1), ("quick", 0, 9)):
        for n in range(5):
            for turn in range(4):
                add(sums, hits, {"pick": "stand-up"}, n, way, "stand-up" if turn < (right if n else 4) else None, 1.0)
        for turn in range(48):
            add(sums, hits, {"pick": None}, -1, way, "stand-up" if turn < wrong else None, 1.0)
    assert verdict(sums, hits) == {"order": (True, True, True), "quick": (False, False, False)}
    print("test: green")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("record", nargs="?")
    given.add_argument("--from", dest="begin", default="00:00")
    given.add_argument("--to", default="23:59")
    given.add_argument("--day", default=datetime.datetime.now(ZONE).strftime("%Y-%m-%d"))
    for what in ("--check", "--kept", "--test"):
        given.add_argument(what, action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    ms = lambda clock: int(datetime.datetime.strptime(f"{given.day} {clock}", "%Y-%m-%d %H:%M").replace(tzinfo=ZONE).timestamp() * 1000)
    found, strange = asked(given.record, ms(given.begin), ms(given.to))
    print(f"{len(found)} questions" + (f". Left out, their text isn't whole or not built as we know: {strange}" if strange else "") + "\n")
    if not found:
        sys.exit("NOTHING READ: no such question in that time")
    check(found)
    if given.check:
        return None
    if not os.environ.get("KEY"):
        sys.exit("ended before the first call: KEY is not set")
    print(flush=True)
    return kept(found) if given.kept else count(shorter.moments(given.record, ms(given.begin), ms(given.to))[0])


if __name__ == "__main__":
    main()
