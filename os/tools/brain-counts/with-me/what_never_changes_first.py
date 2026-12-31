#!/usr/bin/env python3
"""Our server skips what is the same from the first letter on as in the question before. "Does a skill fit?" had the skills in front, which change with the moment, so the whole day behind them was read anew in 74 of 159
(the PM on #13331, 8244522375). With every skill's own sentence first, always the same, then the job, the day, now, and last the names on offer with what changes about them: how much is the same, does it name the same skills, and does it need to think first?

    python3 -B what_never_changes_first.py RECORD --day YYYY-MM-DD --from HH:MM --to HH:MM --check       how much is the same from the first letter on; no model, no key
    KEY=… python3 -B what_never_changes_first.py RECORD --day … --from … --to …                          the picks, by our Qwen, one at a time; URL and MODEL as with `with_me.py`
    KEY=… python3 -B what_never_changes_first.py RECORD --day … --from … --to … --kept                   each question once in its order, a single token as the answer: what the server says it had kept, and the time
    KEY=… python3 -B what_never_changes_first.py RECORD … --part 1/4                                    the same picks in four runs side by side, each with moments of its own; then, without a model:
    … --each 4 --ways whole,order                                                                        at most so many moments of each skill, spread over the stretch, and only these ways
    python3 -B what_never_changes_first.py --sum PRINT PRINT PRINT PRINT                                 what the four found together, and the verdict; none, if a part is missing or ended early
    python3 -B what_never_changes_first.py --test

RECORD: the folder with `day.*.jsonl`, of a build that asked in the old order: the other questions are left out, and it says how many. **They are people's words. They go to the thinking's own model, as they did that day, and nowhere else: this prints numbers and the names of skills.**

**The ways**
- `whole`: word for word as the lamp asked.
- `order`: the same pieces as this checkout's `fits.md` and `fits.rs` have them: all skills with their sentences, job, memory's page, day, now, the names on offer each with its last run and its numbers, "the most recent of these".
  **In the words of its own time:** `fits.md` changed twice on 30 December (12:29 and 12:39, the room's air), and a skill's sentence may have as well. Each question keeps the ones it was asked with, and only the order is another.
  Which skills were on is in no question; here it's every one that was on offer at some time of the stretch, in the lamp's own order.
- `quick`: `order`, and it answers without thinking first.
- `later` (`--check` alone): `order`, and in "now" the clock, the picture and what it saw before stand behind the facts that change more seldom. A fixed order.
- `still` (`--check` alone): `order`, and in "now" each fact that the question before had word for word stands first. What any order inside "now" could reach at the most, not one to build.
- `short` (`--check` alone): `order` with the day cut to its last two minutes and what was said (`said` of `a_shorter_skill_question.py`). A day that loses its older end is another one each time.

**The moments:** every one that brought a skill, four times each way, and forty-eight others spread evenly, once each, asked in turns.

**Bars, set on 31 December, 12:05, before any run.** `--check`: `order` has at least 80 of 100 letters the same as the question before (the PM's).
The picks, for `order` and for `quick`, each held against `whole`:
0. a name that isn't on offer is no pick, as in the lamp; how often one is named is printed;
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
PROMPT = (with_me.LAMP / "thought/fits.md").read_text(encoding="utf-8").strip()
OFFER = "You could use these now:"
CHANGES = re.compile(r" (?=Now: |You last did it |You last asked to start it |Last run |Of its last run: )")
NEWEST = re.compile(r"^The most recent of these was .*\n?", re.M)


def listed(parts):
    """[(name, its sentence, what changes about it)] of those on offer in a question as it was asked until 31 December."""
    each = [line[2:].partition(": ") for line in parts[0].partition(":\n")[2].partition("\n\nYou are told")[0].split("\n") if line.startswith("- ")]
    return [(name, *(CHANGES.split(text, maxsplit=1) + [""])[:2]) for name, _, text in each]


def all_of(found):
    """Every skill with its sentence, in the lamp's own order: a list leaves some out, and changes no order."""
    names, say = [], {}
    for one in found:
        at = 0
        for name, sentence, _ in listed(one["parts"]):
            say.setdefault(name, sentence)
            if name not in names:
                names.insert(at, name)
            at = names.index(name) + 1
    return "\n".join(f"- {name}: {say[name]}" for name in names)


OFTEN = re.compile(r"It is \d|The picture: |What you saw before")


def facts(now):
    """The facts behind "Now:", each with the lines that belong to it."""
    return re.split(r"\n(?! )", now.rstrip("\n").partition("\n")[2])


def rearranged(now, behind):
    each = facts(NEWEST.sub("", now, count=1))
    newest = NEWEST.search(now)
    return "Now:\n" + "\n".join(sorted(each, key=behind)) + "\n" + (newest[0] if newest else "")


HERE, THERE = "how things are now. Has the moment one of them is for just come?", "how things are now, and last which of them you could use now. Has the moment one of those is for just come?"


def job(parts):
    """The first text of its own time, with SKILLS where the list stood and the one sentence that the new order needs. None for one with other words there."""
    head, colon, rest = parts[0].partition(":\n")
    after = rest.partition("\n\nYou are told")[2]
    text = head + colon + "SKILLS\n\nYou are told" + after
    return text.replace(HERE, THERE).strip() if colon and after and text.count(HERE) == 1 else None


def its_own(everyone, one):
    """All skills, each that was on offer with the sentence this very question had."""
    say = {name: sentence for name, sentence, _ in listed(one["parts"])}
    each = [line[2:].partition(": ") for line in everyone.split("\n")]
    return "\n".join(f"- {name}: {say.get(name, sentence)}" for name, _, sentence in each)


def ordered(parts, skills, day=None):
    """The same question with what never changes first: [the skills, the job and the page; the day, now and what's on offer]."""
    _, page, older, now = parts
    newest = NEWEST.search(now)
    now = NEWEST.sub("", now, count=1)
    offered = "".join(f"\n- {name}" + (f": {changes}" if changes else "") for name, _, changes in listed(parts))
    # [`shorter.cut`] takes the empty line before "Now:" for its own.
    moment = ((older + "\n" if older else "") if day is None else day) + now.rstrip("\n") + "\n\n" + OFFER + offered + "\n" + (newest[0] if newest else "")
    return [{"role": "system", "content": job(parts).replace("SKILLS", skills) + ("\n\n" + page if page else "")}, {"role": "user", "content": moment}]


def ask(one, way):
    if way == "whole":
        return one["messages"]
    if way in ("later", "still"):
        system, page, day, now = one["parts"]
        before = one.get("before", ())
        now = rearranged(now, (lambda fact: bool(OFTEN.match(fact))) if way == "later" else lambda fact: fact not in before)
        return ordered([system, page, day, now], one["skills"])
    if way == "short":
        kept = shorter.near(one["parts"][2], one["at"], True)
        return ordered(one["parts"], one["skills"], "Your day so far, oldest first:\n" + "\n".join(kept) + "\n\n" if kept else "")
    return ordered(one["parts"], one["skills"])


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
            pieces = pieces if pieces and job(pieces) else None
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


def left(found):
    """What `order` still has read anew, by where it stands, and how much of each are lines that the question before had as well."""
    sums = collections.Counter()
    names = ("the first text", "the day", "now", "what's on offer")
    pieces = lambda messages: [messages[0]["content"], *re.split(r"(?=^Now:$)|(?=^" + re.escape(OFFER) + "$)", messages[1]["content"], flags=re.M)]
    for one, two in zip(found, found[1:]):
        old, new = ask(one, "order"), ask(two, "order")
        skip, had = same(old, new), set("".join(message["content"] + "\n" for message in old).split("\n"))
        texts = pieces(new)
        # Without a day the second text begins with "Now:".
        for name, text in zip(names if len(texts) == 4 else (names[0], *names[2:]), [text for text in texts if text]):
            anew = text[skip:]
            skip = max(0, skip - len(text))
            sums[name] += len(anew)
            sums[name, "alike"] += sum(len(line) + 1 for line in anew.split("\n") if line in had)
    much = max(1, len(found) - 1)
    print("\n| `order`, read anew in | letters, each | of them in lines that stood in the one before too |\n|---|---:|---:|")
    for name in names:
        print(f"| {name} | {sums[name] / much:.0f} | {sums[name, 'alike'] / much:.0f} |")
    return sums


def check(found):
    print("| way | letters, each | the same as in the one before, of 100 | a quarter of them have at most | broken in the first text |\n|---|---:|---:|---:|---:|")
    out = {}
    for one, two in zip(found, found[1:]):
        two["before"] = set(facts(NEWEST.sub("", one["parts"][3], count=1)))
    for way in ("whole", "order", "later", "still", "short"):
        each = [ask(one, way) for one in found]
        size = [sum(len(one["content"]) for one in messages) for messages in each]
        alike = [same(old, new) for old, new in zip(each, each[1:])]
        shares = sorted(100 * much / most for much, most in zip(alike, size[1:]))
        out[way] = 100 * sum(alike) / max(1, sum(size[1:]))
        first = sum(old[0] != new[0] for old, new in zip(each, each[1:]))
        print(f"| `{way}` | {sum(size) // len(size)} | {out[way]:.0f} | {shares[len(shares) // 4] if shares else 0:.0f} | {first} of {len(alike)} |")
    alike = sum(one["parts"][2] == two["parts"][2] for one, two in zip(found, found[1:]))
    print(f"\n- In {alike} of {len(found) - 1} the day is word for word the same as in the one before: only there can an order inside \"now\" win anything.")
    left(found)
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
    ways = [way for way in WAYS if sums[way, "calls"]]
    print("\n| way | seconds, each | the lamp's own pick named again | another skill there | a skill among the others | one that wasn't on offer |\n|---|---:|---:|---:|---:|---:|")
    for way in ways:
        print(f"| `{way}` | {sums[way, 'took'] / max(1, sums[way, 'calls']):.2f} | {sums[way, 'hit']} of {sums[way, 'at a pick']} | {sums[way, 'else']} | {sums[way, 'named']} of {sums[way, 'at none']} | {sums[way, 'beside']} |")
    print("\n| the lamp's pick, moment by moment | " + " | ".join(f"`{way}`" for way in ways) + " |\n|---|" + "---:|" * len(ways))
    moments = sorted({(skill, n) for _, skill, n in hits})
    for skill, n in moments:
        print(f"| {skill} | " + " | ".join(str(hits[way, skill, n]) for way in ways) + " |")
    print()
    held, share = {}, lambda way, what, among: sums[way, what] / max(1, sums[way, among])
    say = {True: "HELD", False: "missed", None: "says nothing"}
    for way in ways[1:] if "whole" in ways else ():
        often = None if sums["whole", "hit"] < shorter.FEW else 10 * share(way, "hit", "at a pick") >= 8 * share("whole", "hit", "at a pick")
        lost = sum(hits[("whole",) + one] >= 3 and not hits[(way,) + one] for one in moments)
        calm = share(way, "named", "at none") - share("whole", "named", "at none") <= 2 / shorter.OTHERS + 1e-9
        held[way] = (often, not lost, calm)
        print(f"- `{way}`: the pick 8 of 10 as often {say[often]} · no moment lost {say[not lost]} ({lost}) · not oftener among the others {say[calm]}")
    return held


def add(sums, hits, one, n, way, name, took, beside=False):
    sums[way, "beside"] += beside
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


def told_of(part, done, sums, hits):
    """What a part found, in one line of its print, for `summed`."""
    plain = lambda counted: [[key, much] for key, much in counted.items()]
    return "PART " + json.dumps({"part": part, "done": done, "sums": plain(sums), "hits": plain(hits)})


def summed(prints):
    """The parts of one count together. Each must be there once and have come to its end: a verdict over fewer moments would be another count."""
    each = [json.loads(line[5:]) for text in prints for line in text.split("\n") if line.startswith("PART ")]
    of = {one["part"][1] for one in each}
    there = sorted(one["part"][0] for one in each)
    early = [one["part"][0] for one in each if not one["done"]]
    if len(of) != 1 or there != list(range(1, max(of, default=0) + 1)) or early:
        sys.exit(f"NO VERDICT: parts {there} of {sorted(of)}, ended early: {early}")
    sums, hits = collections.Counter(), collections.Counter()
    for one in each:
        for kept_, counted in (("sums", sums), ("hits", hits)):
            counted.update({tuple(key): much for key, much in one[kept_]})
    return verdict(sums, hits)


def share_of(picks, others, part):
    """The jobs of a part: whole moments, so that all calls of one, in every way, are in one run."""
    at, most = part
    mine = lambda n: n % most == at - 1
    return [(n, one) for n, one in enumerate(picks) if mine(n) for _ in range(shorter.TIMES)] + [(-1, one) for n, one in enumerate(others) if mine(n)]


def few(picks, most):
    """At most so many of each skill, spread over all of its own: one that came every minute doesn't stand for the others."""
    if not most:
        return picks
    names = {one["pick"] for one in picks}
    return sorted((one for name in names for one in shorter.spread([one for one in picks if one["pick"] == name], most)), key=lambda one: one["at"])


def count(found, part=None, most=None, ways=WAYS):
    all_, picks = [one for one in found if one["pick"]], few([one for one in found if one["pick"]], most)
    others = shorter.spread([one for one in found if not one["pick"]], shorter.OTHERS)
    jobs = share_of(picks, others, part or (1, 1))
    # Mixed, so that no kind of moment is asked in one go.
    jobs = [jobs[n] for start in range(7) for n in range(start, len(jobs), 7)]
    print(f"\n{len(picks)} moments with a pick, {shorter.TIMES} times each way; {len(others)} others, once each{f'; of these part {part[0]} of {part[1]}' if part else ''}: {len(jobs) * len(ways)} calls", flush=True)
    print("- " + " · ".join(f"{name} {much} of {collections.Counter(one['pick'] for one in all_)[name]}" for name, much in collections.Counter(one["pick"] for one in picks).most_common()), flush=True)
    print(f"- First texts of their own time, the skills aside: {len({job(one['parts']) for one in picks + others})}; of these questions {sum(job(one['parts']) == PROMPT for one in picks + others)} of {len(picks) + len(others)} have this checkout's.\n", flush=True)
    sums, hits, late = collections.Counter(), collections.Counter(), 0
    for at, (n, one) in enumerate(jobs):
        for turn in range(len(ways)):
            way = ways[(turn + at) % len(ways)]
            try:
                text, _, _, took = shorter.call(ask(one, way), ROOM.get(way, "low"))
                late = 0
            except FAILS as why:
                late += 1
                if refused(why, late):
                    print(told_of(part, False, sums, hits)) if part else verdict(sums, hits)
                    sys.exit("ended: it was refused, or two failed in a row")
                continue
            name = shorter.named(text, one["offered"])
            beside = not name and f"- {re.match(r'[^A-Za-z0-9]*([A-Za-z0-9_-]*)', text or '')[1]}: " in one["skills"]
            add(sums, hits, one, n, way, name, took, beside)
        if at % 40 == 39:
            print(f"{at + 1} of {len(jobs)}", flush=True)
    return print(told_of(part, True, sums, hits)) if part else verdict(sums, hits)


def test():
    # As the lamp asked until 31 December: with what changes beside each skill's sentence.
    old = PROMPT.replace(THERE, HERE)
    assert old != PROMPT
    row_, day = [], "Your day so far, oldest first:\nAt 9:40 on Thursday 31 December 2026:\n  - came\n"
    at = int(datetime.datetime(2026, 12, 31, 9, 47, 5, tzinfo=ZONE).timestamp() * 1000)
    now = "\nNow:\nIt is 9:4%d on Thursday 31 December 2026.\nIt is quiet.\nThe most recent of these was stand-up, 5 min ago.\n"
    for n, (skills, more) in enumerate((("- stand-up: a break You last did it 5 min ago.\n- sip-of-water: a sip", ""), ("- sip-of-water: a sip\n- light-out: the lights Now: nobody there (met).", "At 9:46 on Thursday 31 December 2026:\n  - sat down\n"))):
        messages = [{"role": "system", "content": old.replace("SKILLS", skills) + "\n\nTheir page: tea."}, {"role": "user", "content": day + more + now % (6 + n)}]
        row_.append({"what": "asked", "id": f"r-{n}-fits", "at_ms": at + n, "facts": {"cause": "skills", "round": 1}, "words": {"messages": messages}})
    row_.append({"what": "asked", "id": "x-fits", "at_ms": at, "facts": {"cause": "skills", "round": 1}, "words": {"messages": [{"role": "system", "content": "Else."}, {"role": "user", "content": now % 1}]}})
    with tempfile.TemporaryDirectory() as folder:
        pathlib.Path(folder, "day.1.jsonl").write_text("\n".join(map(json.dumps, row_)))
        found, strange = asked(folder, 0, float("inf"))
    assert len(found) == 2 and strange == 1
    # One that was asked in the new order already is told as left out, and not put in order twice.
    found[0]["skills"] = "- stand-up: a break"
    assert shorter.cut([one["content"] for one in ask(found[0], "order")]) is None
    everyone = all_of(found)
    assert everyone == "- stand-up: a break\n- sip-of-water: a sip\n- light-out: the lights", everyone
    for one in found:
        one["skills"] = everyone
    new, then = ask(found[0], "order"), ask(found[1], "order")
    assert new[0] == then[0] and new[0]["content"] == PROMPT.replace("SKILLS", everyone) + "\n\nTheir page: tea."
    assert new[1]["content"] == day + "\nNow:\nIt is 9:46 on Thursday 31 December 2026.\nIt is quiet.\n\n" + OFFER + "\n- stand-up: You last did it 5 min ago.\n- sip-of-water\nThe most recent of these was stand-up, 5 min ago.\n", new[1]["content"]
    assert then[1]["content"].endswith("\n- sip-of-water\n- light-out: Now: nobody there (met).\nThe most recent of these was stand-up, 5 min ago.\n")
    much = check(found)
    assert much["order"] > much["whole"], much
    # Asked in the morning of 30 December, without the words on the room's air, and of a skill with another sentence: both stay as they were.
    air = re.search(r" The room's air is no hint.*?until it clears\.", PROMPT)[0]
    was = [found[0]["parts"][0].replace(air, "").replace("a break", "a rest"), *found[0]["parts"][1:]]
    then_ = ordered(was, its_own(everyone, {"parts": was}))[0]["content"]
    assert air in PROMPT and air not in then_ and THERE in then_ and "- stand-up: a rest\n- sip-of-water: a sip\n- light-out" in then_, then_
    assert job(found[0]["parts"]) == PROMPT and job([was[0].replace(HERE, "Else?")]) is None
    many = [{"pick": name, "at": n} for n, name in enumerate(["air"] * 9 + ["sip"] * 2 + ["air"] * 9)]
    assert [one["pick"] for one in few(many, 4)].count("air") == 4 and len(few(many, 4)) == 6 and few(many, None) is many
    assert max(one["at"] for one in few(many, 4)) > 10, "spread over the stretch"
    now = "Now:\nIt is 9:46 on x.\nThe picture: {}\nIt is quiet.\nJust now, oldest first:\n  - came\nThe most recent of these was a, 5 min ago.\n"
    tail = "The most recent of these was a, 5 min ago.\n"
    assert rearranged(now, lambda fact: bool(OFTEN.match(fact))) == "Now:\nIt is quiet.\nJust now, oldest first:\n  - came\nIt is 9:46 on x.\nThe picture: {}\n" + tail
    assert much["still"] >= much["order"] and much["later"] > much["whole"], much
    anew = left(found)
    assert not anew["the first text"] and anew["the day"] == len("At 9:46 on Thursday 31 December 2026:\n  - sat down\n\n") and anew["now", "alike"] >= len("It is quiet.\n"), anew
    assert sum(anew[name] for name in ("the day", "now", "what's on offer")) == len(then[1]["content"]) - same(new[1:], then[1:])
    assert same([{"content": "ab"}, {"content": "cd"}], [{"content": "ab"}, {"content": "ce"}]) == 3 and same([{"content": "ab"}, {"content": "c"}], [{"content": "abc"}, {"content": "c"}]) == 2
    sums, hits = collections.Counter(), collections.Counter()
    for way, right, wrong in (("whole", 4, 1), ("order", 4, 1), ("quick", 0, 9)):
        for n in range(5):
            for turn in range(4):
                add(sums, hits, {"pick": "stand-up"}, n, way, "stand-up" if turn < (right if n else 4) else None, 1.0)
        for turn in range(48):
            add(sums, hits, {"pick": None}, -1, way, "stand-up" if turn < wrong else None, 1.0)
    assert verdict(sums, hits) == {"order": (True, True, True), "quick": (False, False, False)}
    two = collections.Counter({key: much for key, much in sums.items() if key[0] != "quick"})
    assert verdict(two, hits) == {"order": (True, True, True)}
    # In parts it is the same count: every job once, a moment never in two of them, and the same verdict.
    picks, others = [{"pick": f"p{n}"} for n in range(23)], [{"pick": None, "n": n} for n in range(48)]
    parts = [share_of(picks, others, (at, 4)) for at in (1, 2, 3, 4)]
    whole = share_of(picks, others, (1, 1))
    assert len(whole) == 23 * shorter.TIMES + 48
    assert sorted(map(str, whole)) == sorted(str(job) for jobs in parts for job in jobs)
    assert not {n for n, _ in parts[0] if n >= 0} & {n for n, _ in parts[1] if n >= 0}
    empty = collections.Counter()
    prints = ["200 of 213\n" + told_of((1, 2), True, sums, hits), told_of((2, 2), True, empty, empty) + "\n"]
    assert summed(prints) == {"order": (True, True, True), "quick": (False, False, False)}
    for wrong in (prints[:1], prints + prints[:1], [prints[0], told_of((2, 2), False, empty, empty)], []):
        try:
            summed(wrong)
        except SystemExit as why:
            assert "NO VERDICT" in str(why)
        else:
            raise AssertionError(f"a verdict over {len(wrong)} parts")
    print("test: green")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("record", nargs="?")
    given.add_argument("--from", dest="begin", default="00:00")
    given.add_argument("--to", default="23:59")
    given.add_argument("--day", default=datetime.datetime.now(ZONE).strftime("%Y-%m-%d"))
    for what in ("--check", "--kept", "--test"):
        given.add_argument(what, action="store_true")
    given.add_argument("--part", type=lambda text: tuple(map(int, text.split("/"))))
    given.add_argument("--each", type=int)
    given.add_argument("--ways", type=lambda text: tuple(text.split(",")), default=WAYS)
    given.add_argument("--sum", nargs="+", type=pathlib.Path)
    given = given.parse_args()
    if given.test:
        return test()
    if given.sum:
        return summed([print_.read_text(encoding="utf-8") for print_ in given.sum])
    if given.part and not (len(given.part) == 2 and 1 <= given.part[0] <= given.part[1]):
        sys.exit("--part is one of so many: 1/4")
    if given.ways[0] != "whole" or not set(given.ways) <= set(WAYS):
        sys.exit("--ways begins with whole, which the others are held against")
    ms = lambda clock: int(datetime.datetime.strptime(f"{given.day} {clock}", "%Y-%m-%d %H:%M").replace(tzinfo=ZONE).timestamp() * 1000)
    found, strange = asked(given.record, ms(given.begin), ms(given.to))
    everyone = all_of(found)
    for one in found:
        one["skills"] = its_own(everyone, one)
    print(f"{len(found)} questions" + (f". Left out, their text isn't whole or not built as we know: {strange}" if strange else "") + "\n")
    if not found:
        sys.exit("NOTHING READ: no such question in that time")
    check(found)
    if given.check:
        return None
    if not os.environ.get("KEY"):
        sys.exit("ended before the first call: KEY is not set")
    print(flush=True)
    if given.kept:
        return kept(found)
    answered = shorter.moments(given.record, ms(given.begin), ms(given.to))[0]
    return count([{**one, "skills": its_own(everyone, one)} for one in answered if job(one["parts"])], given.part, given.each, given.ways)


if __name__ == "__main__":
    main()
