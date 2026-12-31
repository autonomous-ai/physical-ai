#!/usr/bin/env python3
"""What a whole thought's text is made of, how much of each part our Qwen reads anew, and what it would be with the last ten minutes whole and the day before them as a page
(piece T of the PM's 8260816815 on #13392: 4,000 letters anew, not 6,000 to 15,000). No model, no key.

    python3 -B its_parts.py RECORD --day 2026-12-31 --from 13:30 --to 14:30
    python3 -B its_parts.py RECORD --day 2026-12-31 --from 08:00 --to 14:30 --said        what the lamp said by itself in that time: how many remarks, how many letters
    python3 -B its_parts.py --test

RECORD: the folder with `day.*.jsonl`. **They are people's words and stay where they are: this prints numbers and the lamp's own headings, never a word of theirs.**

**The parts, in the order they're sent**
- `every lamp's`: the fixed words up to the first that is this lamp's own. One server keeps them once for all lamps.
- `its day`: what memory and the skills give, between the manners and the record. `record`: the fixed words behind it.
- `page`: the page of what was. `before`: the entries but the newest. `newest`: that one with the last step's notes. `moment`: all that is asked now, in its own pieces below.

**Anew, two ways:** `warm`: behind the letters that are the same from the beginning on as in the thought before, as if the server had kept that whole.
`cold`: behind the letters that every lamp has alike, as if it had kept nothing of this lamp's own. With forty thoughts an hour some 90 s lie between two, so cold is what counts.

**`stood already`**: the lines of the moment that the moment before had word for word, but for numbers. They tell nothing new, and some have to be told all the same: how things are now.

**With ten minutes** (`--minutes`): the record's fixed words moved before the day, and only entries whose last step was within them told whole. What's older is on the page, so the words that would go are printed too: nothing of
them may be lost, only told shorter. An estimate of the length, not a text that was asked."""
import argparse, collections, datetime, importlib.util, io, json, pathlib, re, sys, tempfile  # noqa: E401

spec = importlib.util.spec_from_file_location("with_me", pathlib.Path(__file__).resolve().parents[1] / "with-me/with_me.py")
with_me = importlib.util.module_from_spec(spec)
spec.loader.exec_module(with_me)

PARTS = ("every lamp's", "its day", "record", "page", "before", "newest", "moment")
RECORD_STARTS = with_me.texts(with_me.LAMP / "thought")["record"].split("\n")[0] if (with_me.LAMP / "thought/record.md").exists() else "\0"
HEADS = ("What you have done lately", "Events since", "Heard since", "A line you were told before", "Notes you asked", "Moments you chose", "What has happened", "What you saw", "Nothing", "The last words here", "You have the time",
         "You keep this")
HOW = "how things are now"
WHEN = re.compile(r"^At (?:[^:\n]*?)(\d\d):(\d\d)[^\n]*")
LAST = re.compile(r"(?:until|the last at) (?:[^:\n]*?)(\d\d):(\d\d)")


def alike(one, other):
    """How many letters are the same from the beginning on."""
    most = min(len(one), len(other))
    low, high = 0, most
    while low < high:
        middle = (low + high + 1) // 2
        low, high = (middle, high) if one[:middle] == other[:middle] else (low, middle - 1)
    return low


def pieces(moment):
    """[(its heading, its lines)]: whatever isn't indented and begins as no heading does is how things are."""
    out = [[HOW, []]]
    for line in moment.split("\n"):
        if not line.startswith(" "):
            head = next((head for head in HEADS if line.startswith(head)), HOW)
            if out[-1][0] != head:
                out.append([head, []])
        out[-1][1].append(line)
    return out


def still(line):
    return re.sub(r"\d+", "0", line)


def cut(messages, fixed):
    """The seven parts of one ask, `fixed` letters of it every lamp's. None where it isn't built as we know."""
    system = messages[0][1]
    rest = [words for _, words in messages[1:]]
    if messages[0][0] != "system" or not rest or not rest[-1].startswith("A new moment"):
        return None
    page_at = system.rfind("\n\nYour page of what was")
    head, page = (system[:page_at], system[page_at:]) if page_at >= 0 else (system, "")
    record_at = max(head.find(RECORD_STARTS), fixed)
    before = rest[0] if len(rest) == 3 else ""
    newest = rest[-2] if len(rest) >= 2 else ""
    if len(rest) == 2 and newest.startswith("Your time so far"):
        before, newest = newest, ""
    return dict(zip(PARTS, (head[:fixed], head[fixed:record_at], head[record_at:], page, before, newest, rest[-1])))


def entries(before):
    """Each entry's words with the minute of its last step."""
    out = []
    for block in re.split(r"\n(?=At |Earlier)", before.partition("\n")[2]):
        first = WHEN.match(block)
        last = LAST.search(block.split("\n")[0]) or first
        out.append((int(last[1]) * 60 + int(last[2]) if last else None, block))
    return out


def recent(before, at_min, minutes):
    """(the letters of the entries of the last `minutes`, those of the older ones). One with no time on it is old."""
    near = old = 0
    for when, words in entries(before) if before else []:
        if when is not None and (at_min - when) % 1440 <= minutes:
            near += len(words)
        else:
            old += len(words)
    return near, old


def thoughts(folder, since, until):
    """Every whole thought asked in the stretch, answered or not: the server has read each."""
    parts, out, lost = {}, [], 0
    for row in with_me.rows(folder):
        if row.get("what") == "part":
            parts[row["is"]] = row["text"]
        elif row.get("by") == "stream" and row.get("what") == "asked" and row["facts"].get("round", 1) == 1 and row["facts"].get("cause") in ("clock", "change") and since <= row["at_ms"] < until:
            messages = [(one.get("role"), with_me.told(one.get("content"), parts)) for one in with_me.of(row, "words", "messages") or []]
            if messages and all(words is not None for _, words in messages):
                out.append((row["at_ms"], messages, len(row["facts"].get("pictures") or [])))
            else:
                lost += 1
    return sorted(out, key=lambda one: one[0]), lost


def said(found):
    """The lamp's own remarks as its entries tell them, each once: those of an entry in which nobody said anything to it."""
    all_ = {}
    for _, messages, _ in found:
        for _, words in messages[1:-1]:
            for block in re.split(r"\n(?=At |Earlier)", words):
                head, *lines = block.split("\n")
                if not any("they said" in line for line in lines):
                    for line in lines:
                        if re.match(r"  - (?:[^\"]*: )?you said: \"", line):
                            all_[head[:9], line] = len(line)
    return list(all_.values())


def fixed_letters():
    """The letters that every lamp has alike, by this checkout: who it is, its steps and its manners."""
    each = with_me.texts(with_me.LAMP / "thought")
    return sum(len((with_me.LAMP / f"thought/{name}.md").read_text(encoding="utf-8")) for name in ("character", "steps", "manners")) if each else 0


def count(found, minutes):
    sizes, warm, cold, then, cut_old = collections.defaultdict(list), [], [], [], []
    heads, stood = collections.defaultdict(list), collections.defaultdict(list)
    before, lines_before, strange = None, collections.Counter(), 0
    wholes = ["\0".join(words for _, words in messages) for _, messages, _ in found]
    # What every lamp has alike ends where the first two openings part, and never behind the checkout's own fixed words.
    for (at, messages, _), whole in zip(found, wholes):
        fixed = min(fixed_letters(), len(messages[0][1]))
        each = cut(messages, fixed)
        if not each:
            strange += 1
            continue
        for name in PARTS:
            sizes[name].append(len(each[name]))
        warm.append(len(whole) - (alike(before, whole) if before else 0))
        cold.append(len(whole) - fixed)
        when = datetime.datetime.fromtimestamp(at / 1000, with_me.ZONE)
        near, old = recent(each["before"], when.hour * 60 + when.minute, minutes)
        then.append(len(each["its day"]) + len(each["page"]) + near + len(each["newest"]) + len(each["moment"]))
        cut_old.append(old)
        lines = collections.Counter()
        by_head, by_stood = collections.Counter(), collections.Counter()
        for head, its in pieces(each["moment"]):
            for line in its:
                lines[still(line)] += 1
                by_head[head] += len(line) + 1
                by_stood[head] += (len(line) + 1) * (lines_before[still(line)] > 0)
        for head in (*HEADS, HOW):
            heads[head].append(by_head[head])
            stood[head].append(by_stood[head])
        before, lines_before = whole, lines
    return {"sizes": sizes, "warm": warm[1:], "cold": cold, "then": then, "old": cut_old, "heads": heads, "stood": stood, "strange": strange}


def at(values, part):
    return sorted(values)[min(len(values) - 1, int(part * len(values)))] if values else 0


def show(found, lost, minutes, out=sys.stdout):
    all_ = count(found, minutes)
    say = lambda *words: print(*words, file=out)
    gaps = [(b[0] - a[0]) / 1000 for a, b in zip(found, found[1:])]
    say(f"{len(found)} whole thoughts, {lost} with a piece the record hasn't, {all_['strange']} not built as we know; {at(gaps, .5):.0f} s between two in the middle, {at(gaps, .9):.0f} nine in ten; pictures {at([one[2] for one in found], .5)}")
    row = lambda name, values: say(f"{name:32} {at(values, .1):7} {at(values, .5):7} {at(values, .9):7} {sum(values):10}")
    say(f"\n{'letters':32} {'1 in 10':>7} {'middle':>7} {'9 in 10':>7} {'all':>10}")
    for name in PARTS:
        row(name, all_["sizes"][name])
    say("\nread anew")
    row("warm, as laid today", all_["warm"])
    row("cold, as laid today", all_["cold"])
    row(f"cold, with {minutes} minutes", all_["then"])
    row("  the entries that would go", all_["old"])
    say("\nthe moment's pieces, and what of each stood in the moment before already")
    for head in sorted(all_["heads"], key=lambda head: -sum(all_["heads"][head])):
        if sum(all_["heads"][head]):
            row(head, all_["heads"][head])
            row("  stood already", all_["stood"][head])
    return all_


def test():
    assert alike("abcd", "abxd") == 2 and alike("", "a") == 0 and alike("same", "same") == 4
    assert pieces("A new moment\nIt is 9.\nEvents since the last moment:\n  - 1 s ago: x\nNothing has been said for 9 s.") == [
        [HOW, ["A new moment", "It is 9."]], ["Events since", ["Events since the last moment:", "  - 1 s ago: x"]], ["Nothing", ["Nothing has been said for 9 s."]]]
    before = "Your time so far, oldest first:\nAt 09:00:\n  - a\nAt 09:20 on Monday, 3 moments alike, the last at 09:28 on Monday:\n  - bb\nEarlier:\n  - c"
    assert [when for when, _ in entries(before)] == [540, 568, None]
    near, old = recent(before, 570, 10)
    assert near == len("At 09:20 on Monday, 3 moments alike, the last at 09:28 on Monday:\n  - bb") and old == len("At 09:00:\n  - a") + len("Earlier:\n  - c")
    # Over midnight a minute is still near.
    assert recent("Your time so far:\nAt 23:58:\n  - d", 3, 10)[1] == 0
    fixed = "F" * fixed_letters()
    system = lambda day: fixed + day + RECORD_STARTS + "\nrest\n\nYour page of what was, from 1 to 2:\npage"
    ask = lambda day, newest, moment: [("system", system(day)), ("user", before), ("user", newest), ("user", "A new moment (clock).\n" + moment)]
    base = int(datetime.datetime(2026, 12, 31, 9, 30, tzinfo=with_me.ZONE).timestamp() * 1000)
    found = [(base, ask("day", "At 09:29:", "It is 9:30.\nNothing new."), 1), (base + 60_000, ask("day", "At 09:30:", "It is 9:31.\nHeard since the last moment:\n  - secret words"), 1)]
    out = io.StringIO()
    all_ = show(found, 0, 10, out)
    assert all_["sizes"]["its day"] == [3, 3] and all_["sizes"]["page"][0] == len("\n\nYour page of what was, from 1 to 2:\npage") and all_["strange"] == 0
    # The first two differ from the newest entry's minute on: "At 09:29:" against "At 09:30:".
    assert all_["warm"] == [len("30:") + 1 + len(found[1][1][3][1])]
    assert all_["cold"][0] > all_["then"][0] and all_["heads"]["Heard since"][1] > 0 and all_["stood"][HOW][1] == len("A new moment (clock).\nIt is 9:31.\n")
    assert "secret" not in out.getvalue()
    own = "At 09:10 on Monday:\n  - you said: \"Hm.\"\nAt 09:12 on Monday:\n  - they said to you: \"x\"\n  - you said: \"y\""
    assert said([(1, [("system", ""), ("user", own), ("user", "")], 0)] * 2) == [len("  - you said: \"Hm.\"")]
    # As the lamp writes it: a part by its name, and one whose part the record hasn't.
    with tempfile.TemporaryDirectory() as folder:
        rows = [{"what": "part", "is": "h1", "text": "A new moment (clock).\nIt is 1."},
                {"what": "asked", "by": "stream", "id": "a-1", "at_ms": base, "facts": {"cause": "clock", "round": 1, "pictures": [1]}, "words": {"messages": [{"role": "system", "content": system("")}, {"role": "user", "content": {"part": "h1"}}]}},
                {"what": "asked", "by": "stream", "id": "a-2", "at_ms": base, "facts": {"cause": "clock", "round": 1}, "words": {"messages": [{"role": "user", "content": {"part": "none"}}]}},
                {"what": "asked", "by": "stream", "id": "a-3", "at_ms": base, "facts": {"cause": "skills", "round": 1}, "words": {"messages": []}}]
        (pathlib.Path(folder) / "day.1.jsonl").write_text("\n".join(map(json.dumps, rows)))
        some, lost = thoughts(folder, base, base + 1)
        assert len(some) == 1 and lost == 1 and cut(some[0][1], len(fixed))["moment"].endswith("It is 1.")
    print("ok")


def main():
    args = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    args.add_argument("record", nargs="?")
    args.add_argument("--day")
    args.add_argument("--from", dest="since", default="00:00")
    args.add_argument("--to", dest="until", default="23:59")
    args.add_argument("--minutes", type=int, default=10)
    args.add_argument("--said", action="store_true")
    args.add_argument("--test", action="store_true")
    args = args.parse_args()
    if args.test:
        return test()
    when = lambda clock: int(datetime.datetime.fromisoformat(f"{args.day}T{clock}:00").replace(tzinfo=with_me.ZONE).timestamp() * 1000)
    found, lost = thoughts(args.record, when(args.since), when(args.until))
    if not found:
        sys.exit("no whole thought in that stretch")
    if args.said:
        own = said(found)
        return print(f"{len(own)} remarks of its own in {len(found)} thoughts' texts, {sum(own)} letters, {at(own, .5)} in the middle, {at(own, .9)} nine in ten")
    show(found, lost, args.minutes)


if __name__ == "__main__":
    main()
