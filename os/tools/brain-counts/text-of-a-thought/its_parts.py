#!/usr/bin/env python3
"""What a whole thought's text is made of, how much of each part our Qwen reads anew, and what it would be with the last ten minutes whole and the day before them as a page
(piece T of the PM's 8260816815 on #13392: 4,000 letters anew, not 6,000 to 15,000). No model, no key.

    python3 -B its_parts.py RECORD --day 2026-12-31 --from 13:30 --to 14:30
    python3 -B its_parts.py RECORD --day 2026-12-31 --from 08:00 --to 14:30 --said        what the lamp said by itself in that time: how many remarks, how many letters
    python3 -B its_parts.py RECORD --day 2026-12-31 --from 13:30 --to 14:30 --entries     what the entries of the time so far are made of, line by line
    python3 -B its_parts.py RECORD --day 2026-12-31 --from 13:30 --to 14:30 --again       every line of the entries by its opening words, and what the same text told already
    python3 -B its_parts.py RECORD --day 2026-12-31 --from 13:30 --to 14:30 --finds       what its looks found, sentence by sentence: which the same text has told in an earlier find, word for word or nearly
    python3 -B its_parts.py RECORD --day 2026-12-31 --from 13:30 --to 14:30 --pages       how many letters come an hour, and how often the page would be written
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


# What a line of an entry is, by the lamp's own first words; a line of none of these is what a look found, or a rarer thing.
LINES = (("its acts", r"your act: "), ("what it wished to say and didn't", r"your talk: "), ("what it said", r"you (?:said|had just begun)"), ("said to it", r"they said to you: "),
         ("said in the room", r"(?:they said|heard in the room|they said to [^:]*): "), ("looked up", r"(?:you looked up|your search)"), ("a stretch with nothing new", r"then nothing new for "), ("an event by its name", r"[a-z_]+(?: \([^)]*\))?(?: \(\d+ times[^)]*\))?$"))
DAY = re.compile(r" on \w+day \d{1,2} \w+ \d{4}")


def of_entries(words):
    """Counter of letters and of lines by what they are, in the entries of one text."""
    letters, many = collections.Counter(), collections.Counter()
    day = None
    for block in re.split(r"\n(?=At |Earlier)", words):
        head, *lines = block.split("\n")
        if not re.match(r"At |Earlier", head):
            continue
        days = DAY.findall(head)
        again = sum(len(one) for one in days if one == day or days.index(one) < len(days) - 1)
        day = days[-1] if days else day
        for name, size in (("the day, told again", again), ("when it was", len(head) + 1 - again)):
            letters[name] += size
            many[name] += size > 0
        for line in lines:
            if line.startswith("Your notes from your last step"):
                name = "its last notes"
            else:
                bare = re.sub(r"^  - (?:(?:the day before, |\d+ days before, )?\d\d:\d\d: )?", "", line)
                name = next((name for name, first in LINES if re.match(first, bare)), "what a look found, and the rest")
            letters[name] += len(line) + 1
            many[name] += 1
    return letters, many


BARE = re.compile(r"^  - (?:(?:the day before, |\d+ days before, )?\d\d:\d\d: )?")
ACTS = re.compile(r"your act: (move|light|talk|shift|skill|look|note|act)\b")


def program():
    """The program's own words in one text, without tests and comments: a name in one of them could be somebody's (Reviewer 6's way, `with-me/what_is_now.py`)."""
    crates = pathlib.Path(__file__).resolve().parents[3] / "crates"
    files = [path for name in ("world-text", "thought", "mind", "msgs") for path in sorted((crates / name / "src").rglob("*.rs")) if "test" not in path.stem and "tests" not in path.parts]
    text = "\n".join(line for path in files for line in re.split(r"#\[cfg\(test\)\]\n(?:pub )?mod ", path.read_text(encoding="utf-8"))[0].split("\n") if not line.lstrip().startswith("//"))
    return re.sub(r"\s+", " ", re.sub(r"\\\n\s*", "", text))


def opening(bare, own):
    """What a line is, by its first words that the program itself wrote. Nothing else of it is ever printed."""
    act = ACTS.match(bare)
    if act or bare.startswith("your act: "):
        return "your act: " + (act[1] if act else "another")
    words = bare.split()
    for much in range(min(5, len(words)), 1, -1):
        first = " ".join(words[:much])
        if not re.search(r"[\d\"“”()]", first) and first in own:
            return first
    # An event by its name alone or with its facts in brackets, never a word that a sentence begins with.
    event = re.match(r"([a-z]+(?:_[a-z]+)*)(?= \(|$)", bare)
    if event and f'"{event[1]}"' in own:
        return event[1]
    return "a line of other words"


def what_again(words, own):
    """{opening: [letters, lines, letters that stood in an earlier line of the text word for word, those that differ from one by numbers alone or by how they came out]} for every line of the entries."""
    out, whole, near = collections.defaultdict(lambda: [0, 0, 0, 0]), set(), set()
    for line in words.split("\n"):
        if not line.startswith("  - "):
            continue
        bare = BARE.sub("", line)
        rough = re.sub(r"\d+", "0", re.sub(r" \([^()]*\)$", "", bare))
        row = out[opening(bare, own)]
        row[0] += len(line) + 1
        row[1] += 1
        if bare in whole:
            row[2] += len(line) + 1
        elif rough in near:
            row[3] += len(line) + 1
        whole.add(bare)
        near.add(rough)
    return out


def show_again(found, out=sys.stdout):
    all_, own = collections.defaultdict(lambda: [0, 0, 0, 0]), program()
    for _, messages, _ in found:
        for kind, row in what_again("\n".join(words for _, words in messages[1:-1]), own).items():
            all_[kind] = [one + more for one, more in zip(all_[kind], row)]
    print(f"{len(found)} thoughts; a thought's mean\n\n{'begins with':44} {'letters':>8} {'lines':>7} {'told already':>13} {'but for numbers or its end':>27}", file=out)
    small = [0, 0, 0, 0]
    for kind, row in sorted(all_.items(), key=lambda one: -one[1][0]):
        if row[0] / len(found) < 5:
            small = [one + more for one, more in zip(small, row)]
            continue
        print("{:44} {:8.0f} {:7.1f} {:13.0f} {:27.0f}".format(kind, *(one / len(found) for one in row)), file=out)
    print("{:44} {:8.0f} {:7.1f} {:13.0f} {:27.0f}".format("all the others together", *(one / len(found) for one in small)), file=out)


# A word that makes a sentence tell of a change: what it says may be new though all its other words stood there.
TURNS = frozenset("now gone new no not longer back moved different instead again empty full open closed on off left right more less away first another other none nobody up down".split())
SMALL = frozenset("the and with are was were has have had been its their they them that this there here from into onto over under near behind beside where which who still also very same it is a an in of to at by as or be he she his her for".split())
FINDS = ("told already, word for word", "nearly, 8 of 10 words in one earlier sentence, and no word of a change", "nearly, but with a word of a change that wasn't in it", "half to 8 of 10 of its words", "new")


def of_finds(words):
    """Counter of the letters of what looks found, sentence by sentence, each held against the one earlier sentence of the same text that is most like it; `frame` is what the program writes around a find."""
    out, before = collections.Counter(), []
    for line in words.split("\n"):
        bare = BARE.sub("", line)
        if not line.startswith("  - ") or not bare.startswith("you looked"):
            continue
        found = bare.partition('"')[2].rpartition('"')[0]
        out["frame"] += len(line) + 1 - len(found)
        own = []
        for one in re.findall(r"[^.;]+[.;]*", found):
            its = frozenset(re.findall(r"[a-z]+", one.lower())) - SMALL
            if not its:
                out["frame"] += len(one)
                continue
            share, like = max(((len(its & other) / len(its), other) for other, _ in before), default=(0, frozenset()), key=lambda pair: pair[0])
            bare_one = one.strip(" .;").lower()
            kind = (FINDS[0] if any(bare_one == text for _, text in before) else FINDS[4] if share < .5 else FINDS[3] if share < .8 else FINDS[2] if (its & TURNS) - like else FINDS[1])
            out[kind] += len(one)
            own.append((its, bare_one))
        # A find isn't held against itself.
        before += own
    return out


def show_finds(found, out=sys.stdout):
    all_ = collections.Counter()
    for _, messages, _ in found:
        all_ += of_finds("\n".join(words for _, words in messages[1:-1]))
    whole = sum(all_.values())
    print(f"{len(found)} thoughts; a thought's mean: {whole / len(found):.0f} letters of finds\n", file=out)
    for kind in ("frame", *FINDS):
        print(f"{kind:76} {all_[kind] / len(found):7.0f} {100 * all_[kind] / max(1, whole):5.0f} of 100", file=out)


def grown(found):
    """(the letters of entries that the stretch brought, each line once as it came; of these the acts whose words stood in the same text already; the middle of the newest four entries' letters)."""
    before, came, acts, newest = None, 0, 0, []
    for _, messages, _ in found:
        words = "\n".join(words.partition("\n")[2] if words.startswith("Your time so far") else words for _, words in messages[1:-1])
        words = words.partition("\nYour notes from your last step")[0]
        lines = collections.Counter(DAY.sub("", line) for line in words.split("\n"))
        newest.append(sum(len(block) + 1 for block in re.split(r"\n(?=At |Earlier)", words)[-4:]))
        if before is not None:
            told = {BARE.sub("", line) for line in before}
            for line, times in (lines - before).items():
                # An entry's first line says the time of its last step anew each time: it is one.
                if line.startswith("  - "):
                    came += times * (len(line) + 1)
                    acts += times * (len(line) + 1) if "your act: " in line and BARE.sub("", line) in told else 0
        before = lines
    return came, acts, at(newest, .5)


def show_pages(found, out=sys.stdout):
    came, acts, newest = grown(found)
    hours = (found[-1][0] - found[0][0]) / 3_600_000
    print(f"{len(found)} thoughts in {hours:.2f} h; {came / hours:.0f} letters of entries come an hour, {acts / hours:.0f} of them acts told already; the newest four entries have {newest}\n\npages an hour, when one is written at so many letters sent and all but the newest four entries go:", file=out)
    for most in (9_000, 15_000, 24_000):
        room = max(1, most - newest)
        print(f"  at {most:6}: {came / hours / room:5.1f}, without those acts {(came - acts) / hours / room:5.1f}", file=out)


def show_entries(found, out=sys.stdout):
    all_, lines, blocks, spans = collections.defaultdict(list), collections.defaultdict(list), [], []
    for at_ms, messages, _ in found:
        words = "\n".join(words.partition("\n")[2] if words.startswith("Your time so far") else words for _, words in messages[1:-1])
        letters, many = of_entries(words)
        blocks.append(many["when it was"])
        whens = [when for when, _ in entries("\n" + words) if when is not None]
        now = datetime.datetime.fromtimestamp(at_ms / 1000, with_me.ZONE)
        spans.append((now.hour * 60 + now.minute - whens[0]) % 1440 if whens else 0)
        for name in {*all_, *letters}:
            all_[name] += [0] * (len(blocks) - 1 - len(all_[name])) + [letters[name]]
            lines[name] += [0] * (len(blocks) - 1 - len(lines[name])) + [many[name]]
    print(f"{len(found)} thoughts; entries told {at(blocks, .1)} / {at(blocks, .5)} / {at(blocks, .9)}, the oldest {at(spans, .1)} / {at(spans, .5)} / {at(spans, .9)} min back (1 in 10, middle, 9 in 10)\n", file=out)
    print(f"{'letters':36} {'1 in 10':>7} {'middle':>7} {'9 in 10':>7} {'mean':>7} {'lines, mean':>12}", file=out)
    for name in sorted(all_, key=lambda name: -sum(all_[name])):
        values = all_[name]
        print(f"{name:36} {at(values, .1):7} {at(values, .5):7} {at(values, .9):7} {sum(values) / len(blocks):7.0f} {sum(lines[name]) / len(blocks):12.1f}", file=out)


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
    some = "At 09:10 on Monday 28 December 2026:\n  - they said to you: \"secret\"\n  - your act: move.nod (did)\nAt 09:12 on Monday 28 December 2026, 3 moments alike, the last at 09:13 on Monday 28 December 2026: nothing new, and you did nothing.\nAt 09:14 on Monday 28 December 2026:\n  - 09:13: arrived (track-1)\n  - a cup is there\nYour notes from your last step: \"x\""
    letters, many = of_entries(some)
    assert sum(letters.values()) == len(some) + 1 and many["when it was"] == 3 and letters["the day, told again"] == 3 * len(" on Monday 28 December 2026"), letters
    assert many["said to it"] == many["its acts"] == many["an event by its name"] == many["what a look found, and the rest"] == many["its last notes"] == 1, many
    out = io.StringIO()
    show_entries([(base, [("system", ""), ("user", "Your time so far, oldest first:\n" + some), ("user", "x")], 0)] * 2, out)
    assert "entries told 3 / 3 / 3, the oldest 20 / 20 / 20 min back" in out.getvalue() and "secret" not in out.getvalue(), out.getvalue()
    find = "you looked where you had looked for 2 min before, and this is different there now: \"a secret\""
    twice = f"At 09:10:\n  - your act: move nod (did)\n  - {find}\n  - secret words of theirs\nAt 09:12:\n  - 09:11: your act: move nod (did)\n  - your act: move nod (cut)\n  - {find}\n  - {find.replace('2', '3')}"
    again = what_again(twice, program())
    assert [row[1] for row in again.values()] == [3, 3, 1] and again["your act: move"][2] == len("  - 09:11: your act: move nod (did)\n") and again["your act: move"][3] == len("  - your act: move nod (cut)\n"), dict(again)
    looked = again["you looked where you had"]
    assert looked[2] == looked[3] == len(find) + 5 and again["a line of other words"][1] == 1 and "secret" not in again, dict(again)
    out = io.StringIO()
    show_again([(base, [("system", ""), ("user", twice), ("user", "x")], 0)], out)
    assert "you looked where you had" in out.getvalue() and "secret" not in out.getvalue() and "nod" not in out.getvalue(), out.getvalue()
    look = lambda words: f'  - you looked where you had looked 2 min before, and this is different there now: "{words}"'
    told = "\n".join(("At 09:10:", look("A secret cup stands beside the brown notebook; the lid is silver."), "  - a secret cup stands there", look("The secret cup stands beside the brown notebook. The lid is silver; a parrot sings loudly."), look("The secret cup beside the brown notebook is gone; the silver lid shines there")))
    letters = of_finds(told)
    assert letters[FINDS[0]] == len(" The lid is silver;") and letters[FINDS[1]] == len("The secret cup stands beside the brown notebook."), letters
    assert letters[FINDS[2]] == len("The secret cup beside the brown notebook is gone;") and letters[FINDS[3]] == len(" the silver lid shines there"), letters
    assert sum(letters.values()) == sum(len(line) + 1 for line in told.split("\n") if "you looked" in line), letters
    out = io.StringIO()
    show_finds([(base, [("system", ""), ("user", told), ("user", "x")], 0)], out)
    assert "1 thoughts" in out.getvalue() and "secret" not in out.getvalue() and "parrot" not in out.getvalue(), out.getvalue()
    one = "At 09:10 on Monday 28 December 2026:\n  - your act: move nod (did)"
    more = one + "\nAt 09:12 on Monday 28 December 2026:\n  - your act: move nod (did)\n  - secret"
    rows = [(base + n * 1_800_000, [("system", ""), ("user", "Your time so far, oldest first:\n" + words + "\nYour notes from your last step: \"x\""), ("user", "x")], 0) for n, words in enumerate((one, more, more[len(one) + 1:]))]
    act = len("  - your act: move nod (did)\n")
    assert grown(rows)[:2] == (act + len("  - secret\n"), act), grown(rows)
    out = io.StringIO()
    show_pages(rows, out)
    assert "3 thoughts in 1.00 h; 40 letters" in out.getvalue() and "secret" not in out.getvalue(), out.getvalue()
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
    args.add_argument("--entries", action="store_true")
    args.add_argument("--again", action="store_true")
    args.add_argument("--finds", action="store_true")
    args.add_argument("--pages", action="store_true")
    args.add_argument("--test", action="store_true")
    args = args.parse_args()
    if args.test:
        return test()
    when = lambda clock: int(datetime.datetime.fromisoformat(f"{args.day}T{clock}:00").replace(tzinfo=with_me.ZONE).timestamp() * 1000)
    found, lost = thoughts(args.record, when(args.since), when(args.until))
    if not found:
        sys.exit("no whole thought in that stretch")
    if args.entries:
        return show_entries(found)
    if args.pages:
        return show_pages(found)
    if args.again:
        return show_again(found)
    if args.finds:
        return show_finds(found)
    if args.said:
        own = said(found)
        return print(f"{len(own)} remarks of its own in {len(found)} thoughts' texts, {sum(own)} letters, {at(own, .5)} in the middle, {at(own, .9)} nine in ten")
    show(found, lost, args.minutes)


if __name__ == "__main__":
    main()
