#!/usr/bin/env python3
"""Does a thought want the same when it's told the last ten minutes whole and what was before them by its page, as when it's told all of it (piece T of the PM's 8260816815 on #13392)?

    KEY=… python3 -B both_ways.py RECORD --day 2026-12-31 --from 13:30 --to 14:30 [--n 80] [--ways again,order,ten]     our Qwen, one at a time; URL and MODEL as with `with_me.py`
    python3 -B both_ways.py RECORD --day … --from … --to … --check                                                      no model: how many letters each way has behind what every lamp has alike
    python3 -B both_ways.py --test

RECORD: the folder with `day.*.jsonl`, from the morning on, as what the lamp said by itself is gathered from there. **They are people's words. They go to the thinking's own model, as they did that day, and nowhere else: this prints numbers.**

**The ways,** each asked the same moments in turns
- `whole`: word for word as the lamp asked, but for its pictures: the record hasn't got them, and none of the ways has.
- `again`: the same once more. What differs here is the model's own dice, and the measure for the others.
- `order`: the lamp's own day behind all that every lamp has alike. No word is another.
- `ten`: `order`, with the entries of the last ten minutes, those before them on a page that our Qwen writes by `page.md` as on the lamp, and what the lamp said by itself word for word.
  *On the lamp a page takes over once the oldest entry lies twenty minutes back; here it does for every moment, which is the hardest it gets.*

**What is held against `whole`, moment by moment:** does it say something, move, light, use a skill or search, note something, or want nothing at all. Each kind that one has and the other hasn't is a difference.
**Said twice:** a remark that is alike (`what_it_sees.alike`) to one of its own from earlier that day.

**Bars, set on 1 January, 0:33, before any run,** for `order` and `ten` each
1. it differs from `whole` in at most 5 of 100 moments more than `again` does;
2. of no kind has it less than 0.8 or more than 1.25 of the mean of `whole` and `again`, where that is 10 or more;
3. as many whole records as `whole`, but for one;
4. it says something twice no more often than the oftener of `whole` and `again`.
Under 60 moments, or when `again` differs in more than half of them, it shows nothing."""
import argparse, collections, datetime, pathlib, re, sys, time, urllib.error  # noqa: E401

HERE = pathlib.Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent / "qwen"), str(HERE.parent / "with-me")]
import its_parts as its  # noqa: E402
import what_it_sees as sees  # noqa: E402
import with_me  # noqa: E402

WAYS = ("again", "order", "ten")
KINDS = {"talk": "talks", "when they turn to me": "talks", "act": "moves", "look": "moves", "body": "moves", "light": "lights", "task": "skills", "web search": "skills", "skill": "skills", "note": "notes"}
PAGE = (with_me.LAMP / "thought/page.md").read_text(encoding="utf-8").strip()
OWN = "What you said by yourself in that time, word for word, oldest first:"
REMARK = re.compile(r'  - (?:[^"]*: )?you said: "(.*?)"')


def remarks(messages):
    """[(when, words)] of what it said by itself, as the entries of one text tell it."""
    out = []
    for _, words in messages[1:-1]:
        for block in re.split(r"\n(?=At |Earlier)", words):
            head, *lines = block.split("\n")
            if not any("they said" in line for line in lines):
                out += [(head.removeprefix("At ").split(",")[0].rstrip(":"), found[1]) for line in lines if (found := REMARK.match(line))]
    return out


def way_of(one, way, page=None):
    """The messages of `one` in this way. `page` writes a page from a text."""
    if way in ("whole", "again"):
        return [{"role": role, "content": words} for role, words in one["messages"]]
    parts = one["parts"]
    fixed = parts["every lamp's"].rstrip() + "\n\n" + parts["record"].strip()
    system = "\n\n".join(filter(None, (fixed, parts["its day"].strip())))
    if way == "order":
        users = [words for _, words in one["messages"][1:]]
        return [{"role": "system", "content": system + parts["page"]}] + [{"role": "user", "content": words} for words in users]
    clock = datetime.datetime.fromtimestamp(one["at"] / 1000, with_me.ZONE)
    now = clock.hour * 60 + clock.minute
    near, old = [], []
    for when, words in its.entries(parts["before"]) if parts["before"] else []:
        (near if when is not None and (now - when) % 1440 <= 10 else old).append(words)
    told = parts["page"]
    if old:
        first = its.WHEN.match(old[0])
        since = re.search(r"from (.*?) to ", told.split(":\n")[0]) if told else None
        last = old[-1].split("\n")[0].removeprefix("At ").split(",")[0].rstrip(":")
        begins = since[1] if since else old[0].split("\n")[0].removeprefix("At ").split(",")[0].rstrip(":") if first else ""
        told = f"\n\nYour page of what was, from {begins} to {last}:\n" + page("\n\n".join(filter(None, (told.strip(), *old))))
    if one["said"]:
        told += f"\n\n{OWN}\n" + "\n".join(f'- {when}: "{words}"' for when, words in one["said"])
    users = [*(["Your time so far, oldest first:\n" + "\n".join(near)] if near else []), *([parts["newest"]] if parts["newest"] else []), parts["moment"]]
    return [{"role": "system", "content": system + told}] + [{"role": "user", "content": words} for words in users]


def kinds(text):
    """The kinds it wants; None for an answer that isn't a whole record."""
    wished = with_me.wishes(text)
    return None if wished is None else frozenset(KINDS.get(one.replace("_", " "), "other") for one in wished) or frozenset(("nothing",))


def talks(text):
    return re.findall(r"^- *(?:talk|when they turn to me) *: *(.+)", (text or "").split("actions:")[-1], re.M)


def moments(folder, since, until, n):
    """Spread over the stretch, those that tell of more than ten minutes; each with what the lamp had said by itself by then, but what its last ten minutes tell still."""
    day = datetime.datetime.fromtimestamp(since / 1000, with_me.ZONE).replace(hour=0, minute=0)
    found, _ = its.thoughts(folder, int(day.timestamp() * 1000), until)
    said, out = {}, []
    for at, messages, _ in found:
        for one in remarks(messages):
            said.setdefault(one, at)
        parts = its.cut(messages, min(its.fixed_letters(), len(messages[0][1])))
        if parts and at >= since and parts["before"]:
            out.append({"at": at, "messages": messages, "parts": parts, "said": [one for one, when in said.items() if at - when > 600_000]})
    return with_me.spread(out, n)


def judge(got, ways):
    """[(way, what fell)], or a sentence where it shows nothing. `got`: way -> [(kinds or None, whether it said something twice)] in the moments' order."""
    of = len(got["whole"])
    differs = {way: sum(one[0] != was[0] for one, was in zip(got[way], got["whole"])) for way in ways}
    if of < 60 or 2 * differs["again"] > of:
        return f"it shows nothing: {of} moments, `again` differs in {differs['again']}"
    many = lambda way, kind: sum(kind in (one[0] or ()) for one in got[way])
    out = []
    for way in ways:
        if way == "again":
            continue
        fell = []
        if differs[way] - differs["again"] > 0.05 * of:
            fell.append(f"1: differs in {differs[way]}, `again` in {differs['again']}")
        for kind in sorted({*KINDS.values(), "nothing"}):
            mean = (many("whole", kind) + many("again", kind)) / 2
            if mean >= 10 and not 0.8 * mean <= many(way, kind) <= 1.25 * mean:
                fell.append(f"2: {kind} {many(way, kind)}, {mean:.0f} before")
        broken = lambda one: sum(what is None for what, _ in got[one])
        if broken(way) > broken("whole") + 1:
            fell.append(f"3: {broken(way)} are no whole record, {broken('whole')} before")
        twice = lambda one: sum(again for _, again in got[one])
        if twice(way) > max(twice("whole"), twice("again")):
            fell.append(f"4: says {twice(way)} twice, {twice('whole')} and {twice('again')} before")
        out.append((way, fell))
    return out


def letters(messages):
    return sum(len(one["content"]) for one in messages)


def test():
    fixed = "F" * its.fixed_letters()
    before = 'Your time so far, oldest first:\nAt 09:00 on Monday:\n  - you said: "Good morning, cup."\nAt 09:05 on Monday:\n  - they said to you: "x"\n  - you said: "y"\nAt 09:28 on Monday:\n  - a knock'
    base = int(datetime.datetime(2026, 12, 28, 9, 30, tzinfo=with_me.ZONE).timestamp() * 1000)
    messages = [("system", fixed + "\n\nher wish\n\n" + its.RECORD_STARTS + "\nrest\n\nYour page of what was, from 08:00 on Monday to 08:59 on Monday:\nold page"), ("user", before), ("user", "At 09:29 on Monday:\n  - b"), ("user", "A new moment (clock).\nNow.")]
    one = {"at": base, "messages": messages, "parts": its.cut(messages, len(fixed)), "said": remarks(messages)}
    assert one["said"] == [("09:00 on Monday", "Good morning, cup.")]
    order = way_of(one, "order")
    assert order[0]["content"].startswith(fixed + "\n\n" + its.RECORD_STARTS + "\nrest\n\nher wish\n\nYour page of what was") and [each["content"] for each in order[1:]] == [words for _, words in messages[1:]]
    given = []
    ten = way_of(one, "ten", lambda text: given.append(text) or "NEW PAGE")
    assert given[0].startswith("Your page of what was, from 08:00") and "At 09:05" in given[0] and "knock" not in given[0]
    assert "from 08:00 on Monday to 09:05 on Monday:\nNEW PAGE\n\n" + OWN + '\n- 09:00 on Monday: "Good morning, cup."' in ten[0]["content"] and "old page" not in ten[0]["content"]
    assert ten[1]["content"] == "Your time so far, oldest first:\nAt 09:28 on Monday:\n  - a knock" and ten[-1]["content"].startswith("A new moment")
    assert kinds("actions:\n- talk: hello\n- look: left") == {"talks", "moves"} and kinds("actions: none") == {"nothing"} and kinds("no record") is None
    assert talks('actions:\n- talk: say hello\n- act: lean') == ["say hello"]
    same = [(frozenset(("moves",)), False)] * 80
    other = [(frozenset(("nothing",)), False)] * 10 + same[10:]
    ways = ("again", "order", "ten")
    assert judge({"whole": same, "again": same, "order": same, "ten": other}, ways) == [("order", []), ("ten", ["1: differs in 10, `again` in 0"])]
    assert "shows nothing" in judge({"whole": same[:20], "again": same, "order": same, "ten": same}, ways)
    fell = dict(judge({"whole": same, "again": same, "order": [(None, False)] * 2 + same[2:], "ten": [(same[0][0], True)] + same[1:]}, ways))
    assert fell["order"][0].startswith("3:") and fell["ten"] == ["4: says 1 twice, 0 and 0 before"]
    print("ok")


def main():
    args = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    args.add_argument("record", nargs="?")
    args.add_argument("--day")
    args.add_argument("--from", dest="since", default="00:00")
    args.add_argument("--to", dest="until", default="23:59")
    args.add_argument("--n", type=int, default=80)
    args.add_argument("--ways", default=",".join(WAYS))
    args.add_argument("--check", action="store_true")
    args.add_argument("--test", action="store_true")
    args = args.parse_args()
    if args.test:
        return test()
    when = lambda clock: int(datetime.datetime.fromisoformat(f"{args.day}T{clock}:00").replace(tzinfo=with_me.ZONE).timestamp() * 1000)
    found = moments(args.record, when(args.since), when(args.until), args.n)
    if not found:
        sys.exit("no thought there that tells of more than its newest entry")
    ways = tuple(way for way in WAYS if way in args.ways.split(",") or way == "again")
    fixed = its.fixed_letters() + len(found[0]["parts"]["record"])
    if args.check:
        for way in ("whole", *ways[1:]):
            # The page a model would write is 150 words at the most, some 900 letters.
            sizes = [letters(way_of(one, way, lambda _: "x" * 900)) for one in found]
            alike = its.fixed_letters() if way == "whole" else fixed
            print(f"{way}: behind what every lamp has alike {its.at(sizes, .5) - alike} letters in the middle, {its.at(sizes, .9) - alike} nine in ten; {len(found)} moments")
        return None
    got, spent = collections.defaultdict(list), collections.Counter()
    write = lambda text: with_me.call([{"role": "system", "content": PAGE}, {"role": "user", "content": text}], None).strip()
    for one in found:
        own = [sees.bag(words) for _, words in one["said"]]
        for way in ("whole", *ways):
            for again in (True, False):
                try:
                    messages = way_of(one, way, write)
                    began = time.time()
                    text = with_me.call(messages, None)
                    break
                except (urllib.error.URLError, TimeoutError) as error:
                    if not again:
                        sys.exit(f"the model doesn't answer ({type(error).__name__}); {len(got['whole'])} moments asked, no verdict")
                    time.sleep(5)
            spent[way] += time.time() - began
            got[way].append((kinds(text), any(sees.alike(sees.bag(words), was) for words in talks(text) for was in own)))
    names = sorted({*KINDS.values(), "nothing"})
    print("| | differs from `whole` | " + " | ".join(names) + " | no whole record | said twice | s an answer |\n|---|" + "---:|" * (len(names) + 4))
    for way in ("whole", *ways):
        cells = [sum(one[0] != was[0] for one, was in zip(got[way], got["whole"]))] + [sum(name in (one[0] or ()) for one in got[way]) for name in names]
        print(f"| {way} | " + " | ".join(map(str, cells)) + f" | {sum(one[0] is None for one in got[way])} | {sum(one[1] for one in got[way])} | {spent[way] / len(found):.1f} |")
    verdict = judge(got, ways)
    print(f"\n{len(found)} moments. " + (verdict if isinstance(verdict, str) else " · ".join(f"**{way}: {'held' if not fell else 'fell, ' + '; '.join(fell)}**" for way, fell in verdict)))


if __name__ == "__main__":
    main()
