#!/usr/bin/env python3
"""Somebody says "dimmer", and the lamp goes by another word. Did any reading it had have the right one, and would waiting have brought it (PM, #13196, 8223289540, D2)?

    python3 -B -I what_mattered.py RUN ...      played lists, each a folder with cases.jsonl and the bus; no model
    python3 -B -I what_mattered.py --test

Topics: hearing/line, mind/decision, act/progress. It prints ids, the words that *we played*, and seconds. What the lamp made of them isn't printed, nor anything somebody else said.
A line that calls the lamp out of the room is read by the quick reader first and then whole by the better one, and its answer waits for that. A talk's line goes to the better reader from its first sound, in pieces and in one piece side by side, and the one piece has the word (Hear 2, 8223694575): so there, too, it was heard whole by the better reader, though no second reading is told.

  a word that matters   each of the request but its name, the greeting and small words (SMALL). A number and its word are one, "27" and "twenty-seven", and so are "cosy" and "cozy", "metre" and "meter"
  went by               the newest reading there was as the answer to it began: its first word, its first act, or the mind's decision, whichever was told first. No answer: the last reading of all
                        An answer is begun in silence some tenths before that, so a reading that came just before may not have been in it
  where it was          for each word missing there: "later" in a reading that came only behind that, and how much; "before", in one it had already and that a newer one took the place of; "the other language's";
                        "nowhere", and then whether the better reader had heard the line whole at all
Set on 30 December before any run. Of the words missing in what the answer went by: half and more had come later, within 2 s: then an act waits for them. Half and more nowhere though the better reader heard it whole: then it's the reader and the room, and no wait helps.
Half and more nowhere, and the quick reader alone had them: then the better one has to hear that sound, off the lamp, before anybody builds. Half and more before: then a newer reading takes right words away, and the readings want comparing. Fewer than 10 words missing over all lists: no verdict."""
import argparse, collections, json, os, re, statistics, sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "told_as_finished"))
import changed, second_lines, why_it_took_them

TOPICS = ("hearing/line", "mind/decision", "act/progress")
SECOND = ("better", "none", "not_read")
SMALL = set("""a an the and or but so then than that this these those there here is are was were be been am im its it i me my mine you your yours we us our he she they them his her their of to in on at for from by with as if do does did dont can could will would
    shall should may might must have has had just please hey hi hello oh um uh well okay ok yes no lamp what whats which who whos how when where why some any one again about into over out bit little more very really like know tell say me""".split()) - {"on", "out", "no", "yes", "more", "again", "one"}
SAME = {"cozy": "cosy", "color": "colour", "gray": "grey", "favorite": "favourite", "center": "centre", "meter": "metre", "centimeter": "centimetre", "kilometer": "kilometre", "liter": "litre", "theater": "theatre", "o": "zero"}
SAME |= {one + "s": other + "s" for one, other in SAME.items() if other != "zero"}
ONES = "zero one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen sixteen seventeen eighteen nineteen".split()
TENS = "twenty thirty forty fifty sixty seventy eighty ninety".split()
WAIT_MS = 2_000
WHOLE, QUICK = "though the better reader heard it whole", "and the quick reader alone heard it"


def spoken(figures):
    """27 as twenty, seven: the first runs of this script took "27" and "ninety" beside "90" for misheard words."""
    n = int(figures)
    if n >= 1_000 or len(figures) > 1 and figures[0] == "0":
        return [figures]
    tens = [ONES[n % 100]] if n % 100 < 20 else [TENS[n % 100 // 10 - 2]] + [ONES[n % 10]] * (n % 10 > 0)
    return tens if n < 100 else [ONES[n // 100], "hundred"] + tens * (n % 100 > 0)


def words_of(text):
    """The words, figures as they're spoken, "56cm" and "5:30" apart, one spelling for each."""
    apart = re.sub(r"(?<=\d)(?=[^\W\d_])|(?<=[^\W\d_])(?=\d)", " ", (text or "").lower())
    out = []
    for word in second_lines.plain(apart):
        out += spoken(word) if word.isascii() and word.isdigit() else ["centimetres"] if word == "cm" else [SAME.get(word, word)]
    return out


def judge(cases, bus):
    lines, begun, told_as = {}, {}, {}
    for at, topic, body in bus:
        if topic == "hearing/line" and body.get("line"):
            line = lines.setdefault(body["line"], {"start": (body.get("start_us") or 0) / 1000, "opened": at, "until": at, "readings": [], "by": None})
            line["by"] = (body.get("sound") or {}).get("heard_by") or line["by"]
            again = body.get("again")
            if not line["readings"] or not body.get("final"):
                line["until"] = at
            row = (words_of(body.get("words")), words_of((body.get("other_reading") or {}).get("words")), again)
            if (body.get("words") or again in SECOND) and (not line["readings"] or line["readings"][-1][1:] != row):
                line["readings"].append((at, *row))
        elif topic == "mind/decision" and body.get("cause") == "line":
            for name in (body["cause_id"], *(body.get("also") or [])):
                begun[name] = min(at, begun.get(name, at))
                told_as.setdefault(body["id"], []).append(name)
    for at, topic, body in bus:
        if topic == "act/progress" and body.get("status") == "started":
            for name in {body.get("asked_by")} | set(told_as.get(body.get("cause"), [])):
                if name in lines:
                    begun[name] = min(at, begun.get(name, at))
    lag = min((line["opened"] - line["start"] for line in lines.values() if line["start"]), default=0)
    out = []
    for number, parts in cases:
        named = [part for part in parts if "lamp" in second_lines.plain(part["words"])[:3]]
        its = named or (parts if len(parts) == 1 else [])
        if not its or not its[0]["words"]:
            continue
        part = its[0]
        wanted = [word for word in dict.fromkeys(words_of(part["words"])) if word not in SMALL]
        over = [(name, line) for name, line in lines.items() if line["start"] + lag < part["to"] - 200 and line["until"] > part["from"] + 200]
        read = [(at, words, other, again, name) for name, line in over for at, words, other, again in line["readings"]]
        read.sort(key=lambda row: row[0])
        answered = min((begun[name] for name, _ in over if name in begun), default=None)
        went = {}
        for at, words, other, again, name in read:
            if answered is None or at <= answered:
                went[name] = words
        by = {word for words in went.values() for word in words}
        twice = any(again in ("better", "none") for _, _, _, again, _ in read) or any(line["by"] == "nova" for _, line in over)
        missing = []
        for word in wanted:
            if word in by:
                continue
            later = next((at - answered for at, words, _, _, _ in read if answered is not None and at > answered and word in words), None)
            where = "later" if later is not None else "before" if any(word in words for _, words, _, _, _ in read) else "the other language's" if any(word in other for _, _, other, _, _ in read) else "nowhere"
            missing.append((word, where, later))
        first = next((words for _, words, _, again, _ in read if again == "coming"), None)
        second = next((words for _, words, _, again, _ in read if again == "better"), None)
        gained = lost = None
        if first is not None and second is not None:
            gained, lost = sum(word in second and word not in first for word in wanted), sum(word in first and word not in second for word in wanted)
        out.append({"id": number, "of": len(wanted), "missing": missing, "twice": twice, "by": "+".join(sorted({line["by"] or "not told" for _, line in over})) or "no line", "answered": answered is not None, "gained": gained, "lost": lost})
    return out


def report(name, found, out=print):
    out(f"\n## {name}\n{len(found)} requests, {sum(one['of'] for one in found)} words that matter; {sum(bool(one['missing']) for one in found)} requests with one missing in what the answer went by")
    rows = [one for one in found if one["missing"]]
    if rows:
        out("\n| request | missing: the word we played, and where it was | the better reader heard it whole | who read it | an answer began |\n|---|---|---|---|---|")
        for one in rows:
            its = "; ".join(f"{word}: {where}{'' if later is None else f', {later / 1000:.1f} s'}" for word, where, later in one["missing"])
            out(f"| {one['id']} | {its} | {'yes' if one['twice'] else 'no'} | {one['by']} | {'yes' if one['answered'] else 'no'} |")
    both = [one for one in found if one["gained"] is not None]
    out(f"\nread first and then whole: {len(both)} requests; words that matter gained by the second reading {sum(one['gained'] for one in both)}, lost by it {sum(one['lost'] for one in both)}")


def verdict(found, out=print):
    words = [(where, later, one["twice"]) for one in found for _, where, later in one["missing"]]
    count = collections.Counter("later, within 2 s" if where == "later" and later <= WAIT_MS else "later than 2 s" if where == "later" else f"nowhere, {WHOLE if twice else QUICK}" if where == "nowhere" else where for where, later, twice in words)
    out(f"\n## all together\n{len(words)} words missing in {sum(bool(one['missing']) for one in found)} of {len(found)} requests\n\n| where the right word was | words |\n|---|---:|")
    for name, many in count.most_common():
        out(f"| {name} | {many} |")
    later = [late for where, late, _ in words if where == "later"]
    if later:
        out(f"\nthe later ones came {statistics.median(later) / 1000:.1f} s behind the beginning of the answer in the middle, the longest {max(later) / 1000:.1f}")
    half = lambda name: 2 * count[name] >= len(words)
    out("\n**" + ("no verdict: fewer than 10 words missing" if len(words) < 10 else "an act waits for the second reading" if half("later, within 2 s") else "the reader and the room: no wait helps" if half(f"nowhere, {WHOLE}") else "let the better reader hear that sound, off the lamp, before anybody builds" if half(f"nowhere, {QUICK}") else "a newer reading takes right words away: compare them" if half("before") else "no one cause has half of them") + "**")


def test():
    assert words_of("Half of ninety, twenty-seven, 180 centimetres in a metre.") == words_of("half of 90, 27, one hundred eighty cm in a meter") and words_of("56cm at 5:30") == ["fifty", "six", "centimetres", "at", "five", "thirty"] and words_of("1984 007") == ["1984", "007"], words_of("180 cm")
    assert words_of("seventeen") != words_of("seventy") and words_of("nod") != words_of("not")
    heard = lambda at, line, start, words, final=True, again=None, by="parakeet", other=None: (at, "hearing/line", {"line": line, "start_us": start * 1000, "words": words, "final": final, "again": again, "sound": {"heard_by": by}, "other_reading": other and {"language": "vi", "words": other}})
    decided = lambda at, line, name: (at, "mind/decision", {"id": name, "cause": "line", "cause_id": line})
    case = lambda number, at, *words: (number, [{"from": at + 1_500 * n, "to": at + 1_500 * n + 1_400, "words": one} for n, one in enumerate(words)])
    cases = [case("late", 1_000, "Hey Lamp, a bit dimmer, please."), case("both", 21_000, "Hey Lamp, look up."), case("once", 41_000, "Make it cosy, twenty times."), case("before", 61_000, "Hey Lamp, buy bread."), case("others", 81_000, "Hey Lamp, blue.", "I said secret things to Anna."), case("none", 101_000, "Good morning.", "Same to you."), case("silent", 121_000, "Hey Lamp, nod.")]
    bus = sorted([heard(1_300, "a", 1_000, "Hey", False), heard(2_600, "a", 1_000, "Hey Lamp, a bit deliver", again="coming"), decided(3_000, "a", "d1"), heard(3_600, "a", 1_000, "Hey Lamp, a bit dimmer, please.", again="better"), heard(3_700, "a", 1_000, "Hey Lamp, a bit dimmer, please.", again="better"),
                  heard(21_300, "b", 21_000, "Hey", False), heard(22_600, "b", 21_000, "Hey Lamp, look at", again="coming"), heard(23_000, "b", 21_000, "Hey Lamp, look at", again="better"), decided(23_400, "b", "d2"),
                  heard(41_300, "c", 41_000, "Make", False, by="nova"), heard(42_600, "c", 41_000, "Make it cozy, 20 rhymes", by="nova"), decided(43_000, "c", "d3"),
                  heard(61_300, "d", 61_000, "Hey Lamp buy bread", False), heard(62_600, "d", 61_000, "Hey Lamp, buy red.", other="mua bread"), (62_900, "act/progress", {"id": "x", "status": "started", "kind": "speech", "asked_by": "d"}), decided(65_000, "d", "d4"),
                  heard(81_300, "e", 81_000, "Hey Lamp, blew. I said secret things to Anna.", by=None), decided(84_000, "e", "d5"), heard(121_300, "f", 121_000, "Hey Lamp, not.")], key=lambda row: row[0])
    found = {one["id"]: one for one in judge(cases, bus)}
    assert list(found) == ["late", "both", "once", "before", "others", "silent"], list(found)
    assert found["late"]["missing"] == [("dimmer", "later", 600)] and (found["late"]["gained"], found["late"]["lost"]) == (1, 0), found["late"]
    assert found["both"]["missing"] == [("up", "nowhere", None)] and found["both"]["twice"], found["both"]
    assert found["once"]["missing"] == [("times", "nowhere", None)] and found["once"]["twice"] and found["once"]["by"] == "nova", found["once"]
    assert found["before"]["missing"] == [("bread", "before", None)], found["before"]
    assert found["others"]["missing"] == [("blue", "nowhere", None)] and found["silent"]["missing"] == [("nod", "nowhere", None)] and not found["silent"]["answered"] and not found["silent"]["twice"]
    said = []
    report("made", list(found.values()), said.append), verdict(list(found.values()), said.append)
    text = "\n".join(said)
    assert not any(word in text.lower() for word in ("secret", "anna", "deliver", "rhymes", "blew")) and "| later, within 2 s | 1 |" in text and "no verdict" in text, text
    end = lambda where, later, twice: (lambda lines: (verdict([{"missing": [("w", where, later)], "twice": twice}] * 12, lines.append), lines[-1])[1])([])
    assert "an act waits" in end("later", 900, True) and "no wait helps" in end("nowhere", None, True) and "off the lamp" in end("nowhere", None, False) and "compare them" in end("before", None, True) and "no one cause" in end("later", 9_000, True)
    print("all as it should be")


def numbered(run):
    path = next(os.path.join(run, one) for one in ("cases.jsonl", "cases.jsonl.gz") if os.path.isfile(os.path.join(run, one)))
    import gzip
    with (gzip.open(path, "rt") if path.endswith(".gz") else open(path)) as file:
        return [(case.get("id", str(n)), second_lines.parts_of(case)) for n, case in enumerate(map(json.loads, filter(str.strip, file)), 1) if case.get("said")]


def main():
    asks = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    asks.add_argument("run", nargs="*"), asks.add_argument("--test", action="store_true")
    given = asks.parse_args()
    if given.test:
        return test()
    if not given.run:
        asks.error("which plays?")
    changed.WANTED, every = TOPICS, []
    for run in given.run:
        bus = sorted(why_it_took_them.rows([run]), key=lambda row: row[0])
        missing = [topic for topic in TOPICS if not any(row[1] == topic for row in bus)]
        if missing:
            print(f"\n## {os.path.basename(run.rstrip('/'))}\nnot in this record, so not counted: {', '.join(missing)}")
            continue
        found = judge(numbered(run), bus)
        report(os.path.basename(run.rstrip("/")), found)
        every += found
    verdict(every)


if __name__ == "__main__":
    main()
