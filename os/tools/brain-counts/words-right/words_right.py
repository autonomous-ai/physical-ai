"""Are the words right, and how soon? Every line that was played to a lamp, against what its ear made of it.

  words_right.py FOLDER ... [--day 2026-12-28] [-v]      a list's folder (cases.jsonl[.gz]), or one that holds such folders

Three rows out of one reading: `pai-hear` (the words that count in the end), Parakeet (the first words) and Deepgram's Nova (the better ones).
A line is right only when every word is: spelling, numbers as digits or words, and "a"/"the" don't count. The name in front is told apart,
as `name/heard` and the judge have it from elsewhere too. Of a wrong line the played words that were lost are named, as they stand in the list; what was heard in their place is only counted. `-v` prints that
too, for the Mac it is on alone.
"""
import collections, datetime, difflib, gzip, json, math, os, re, statistics, sys, unicodedata

ONES = "zero one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen sixteen seventeen eighteen nineteen".split()
TENS = {word: 10 * n for n, word in enumerate("twenty thirty forty fifty sixty seventy eighty ninety".split(), 2)}
SAME = {"colour": "color", "okay": "ok", "grey": "gray", "favourite": "favorite", "whats": "what is", "its": "it is", "im": "i am", "thats": "that is", "ill": "i will",
        "youre": "you are", "dont": "do not", "cant": "can not", "cannot": "can not", "lets": "let us", "wheres": "where is", "whos": "who is", "hows": "how is"}
VIETNAMESE = {word: str(n) for n, word in enumerate("không một hai ba bốn năm sáu bảy tám chín mười".split())}
CALL = re.compile(r"\W*(hey|hi|ok|okay)?\W*lamp\b", re.I)


def vowel(word):
    """Where the tone stands in a Vietnamese word is a matter of the hand: "hoà" and "hòa" are one."""
    marks = [mark for mark in unicodedata.normalize("NFD", word) if mark in "\u0300\u0301\u0303\u0309\u0323"]
    bare = "".join(mark for mark in unicodedata.normalize("NFD", word) if mark not in marks)
    return unicodedata.normalize("NFC", bare) + "".join(marks)


def plain(words):
    words = unicodedata.normalize("NFC", re.sub(r"\[\[.*?\]\]", " ", words)).lower().replace("’", "'")
    words = re.sub(r"\b([ap])\.\s?m\b\.?", r"\1m", words).replace("'", "").replace("%", " percent ").replace("°", " degrees ")
    out = []
    for word in re.findall(r"\d+|[^\W\d_]+", words):
        for one in SAME.get(word, word).split():
            if one in ("a", "an", "the"):
                continue
            tens = out and out[-1] in map(str, TENS.values()) and out[-1] != "0"
            if one in ONES and tens and 0 < ONES.index(one) < 10:
                out[-1] = str(int(out[-1]) + ONES.index(one))
            elif not one.isascii() or one in ("hai", "ba"):
                out.append(VIETNAMESE.get(one) or vowel(one))
            else:
                out.append(str(ONES.index(one)) if one in ONES else str(TENS[one]) if one in TENS else one)
    return out


def judge(heard, said):
    """What became of the words: right, or what is wrong with them; how many of the words said are there; was the name written."""
    called = CALL.match(re.sub(r"\[\[.*?\]\]", " ", said)) is not None
    want, got = plain(said), plain(heard)
    named = not called or "lamp" in got[:4]
    if called:
        want = want[want.index("lamp") + 1:]
        # Whatever stands in the name's place is the name's matter: up to three words in front.
        starts = [got[got.index("lamp") + 1:]] if "lamp" in got[:4] else [got[k:] for k in range(min(4, len(got) + 1))]
    else:
        starts = [got]
    if not want:
        return "right" if named else "the name", 1 if named else 0, 1, named
    best = max(starts, key=lambda g: difflib.SequenceMatcher(None, g, want, autojunk=False).ratio())
    there = sum(m.size for m in difflib.SequenceMatcher(None, best, want, autojunk=False).get_matching_blocks())
    if "".join(best) == "".join(want):
        return "right", len(want), len(want), named
    if not got:
        why = "no words"
    elif there == len(want):
        why = "more words"
    elif there == len(best):
        why = "words missing"
    else:
        why = "another word"
    return why, there, len(want), named


def lost(heard, said):
    """[`gone_of`] as a table shows it."""
    gone, more = gone_of(heard, said)
    return " ".join(gone) or "none", more


def gone_of(heard, said):
    """The played words that aren't there, and how many others are; without the name and what stands in its place."""
    want, got = plain(said), plain(heard)
    if CALL.match(re.sub(r"\[\[.*?\]\]", " ", said)):
        want = want[want.index("lamp") + 1:]
        got = got[got.index("lamp") + 1:] if "lamp" in got[:4] else max((got[k:] for k in range(min(4, len(got) + 1))), key=lambda g: difflib.SequenceMatcher(None, g, want, autojunk=False).ratio())
    gone, more = [], 0
    for what, a, b, c, d in difflib.SequenceMatcher(None, want, got, autojunk=False).get_opcodes():
        if what != "equal":
            gone += want[a:b]
            more += d - c
    return gone, more


def extra(heard, said):
    """Of a line with every played word and more: where the others stand, and whether they are played words over again."""
    want, got = plain(said), plain(heard)
    called = CALL.match(re.sub(r"\[\[.*?\]\]", " ", said)) is not None
    if called:
        want = want[want.index("lamp") + 1:]
        got = got[got.index("lamp") + 1:] if "lamp" in got[:4] else got
    out = collections.Counter()
    for what, a, b, c, d in difflib.SequenceMatcher(None, want, got, autojunk=False).get_opcodes():
        if d > c and what != "equal":
            where = "in front" if a == 0 else "behind" if a == len(want) else "in the middle"
            out[f"{where}, {'the lamp\'s name again' if set(got[c:d]) <= {'hey', 'lamp'} else 'played words again' if set(got[c:d]) <= set(want) else 'other words'}, {d - c}"] += 1
    return out


# How a list names what was typed to the lamp and not played: no ear had it.
TYPED = "in writing"


def lists(paths):
    for path in paths:
        for folder, _, files in os.walk(path):
            name = next((f for f in ("cases.jsonl", "cases.jsonl.gz") if f in files), None)
            if name:
                yield os.path.basename(folder.rstrip("/")), os.path.join(folder, name)


def cases(file):
    with (gzip.open if file.endswith("gz") else open)(file, "rt") as stream:
        for line in stream:
            try:
                case = json.loads(line)
            except ValueError:
                continue
            if isinstance(case, dict) and case.get("said"):
                yield case


def kind(said, words, quiet_ms, over_voice, case):
    if not words.isascii():
        return "another language"
    if beside := re.match(r"loud12-(tv|many|music)-", case):
        return {"tv": "over a television", "many": "beside others who talk", "music": "over music"}[beside[1]]
    if re.fullmatch(r"soft15-\d-[12]0", case):
        return "a soft voice"
    if over_voice:
        return "into its own words"
    n = len(plain(words)) - 2 * bool(CALL.match(words))
    if n <= 0:
        return "its bare name"
    if n <= 2:
        return "a word or two"
    if n >= 12:
        return "a long one"
    if CALL.match(words):
        return "a call at rest" if quiet_ms > 35_000 else "a call in a talk"
    return "without its name"


BESIDE = ("over a television", "beside others who talk", "over music")
# How long behind its end a question among others is still looked for: the line may stay open while they talk.
AMONG_MS = 20_000


def taken_for_it(events, begin, until):
    """Which lines the ear or the mind settled as said to the lamp in that time. Beside a television or people the others have lines too, and the call may lie in one that was open before
    it: what somebody meets is what the lamp took as theirs."""
    open_ = [e["b"]["line"] for e in events if e["t"] == "call/verdict" and begin <= e["at"] < until and e["b"].get("line") and e["b"].get("settled") and (e["b"].get("called") or {}).get("open")]
    return list(dict.fromkeys(open_))


def behind(events, told, mine):
    """What stood at the last pause of its only line and what at the end, if nobody spoke between the two (`hearing/turn`) and the quick reader
    had both. "unseen" where the turns aren't in the record, "unsure" where they and the length of the speech disagree."""
    has = [e for e in told if e["b"].get("words")]
    pauses = [e for e in has if e["b"].get("until_us") and not e["b"].get("final")]
    ends = [e for e in has if e["b"].get("final")]
    if len(mine) != 1 or not pauses or not ends or any((e["b"].get("sound") or {}).get("heard_by") != "parakeet" for e in (pauses[-1], ends[-1])):
        return None
    turns = [e for e in events if e["t"] == "hearing/turn" and e["b"].get("line") == mine[0]]
    if not turns:
        return "unseen"
    if any(pauses[-1]["at"] < e["at"] <= ends[-1]["at"] and e["b"].get("state") in ("speaking", "resumed", "goes_on") for e in turns):
        return None
    # The turns say that nobody spoke, and the line has more speech in it than at its pause: one of the two is wrong, so nothing is known.
    long = [(e["b"].get("sound") or {}).get("for_ms") for e in (pauses[-1], ends[-1])]
    if None in long or long[0] != long[1]:
        return "unsure"
    return pauses[-1]["b"]["words"], ends[-1]["b"]["words"]


def played(list_name, file):
    last = 0
    for case in cases(file):
        events = sorted((e for e in case.get("events", []) if isinstance(e.get("b"), dict)), key=lambda e: e["at"])
        lines = [e for e in events if e["t"] == "hearing/line" and e["b"].get("line")]
        said = [s for s in case["said"] if s.get("from") and s.get("to") and s.get("words")]
        voice = [e for e in events if e["t"] == "voice/state"]
        spoke = [e["at"] for e in events if e["t"] in ("voice/phrase", "voice/saying")]
        for k, s in enumerate(said):
            begin, end = s["from"], s["to"]
            upto = said[k + 1]["from"] if k + 1 < len(said) else end + 6_000
            old = {e["b"]["line"] for e in lines if e["at"] < begin - 300}
            mine = list(dict.fromkeys(e["b"]["line"] for e in lines if begin - 300 <= e["at"] < upto and e["b"]["line"] not in old))
            late = 9_000
            if kind(s, s["words"], 0, False, str(case.get("id"))) in BESIDE:
                late = AMONG_MS
                mine = taken_for_it(events, begin, min(upto, end + late) if k + 1 < len(said) else end + late)
            told = [e for e in lines if e["b"]["line"] in mine and (late == 9_000 or e["at"] >= begin) and e["at"] < end + late and not e["b"].get("since_name") and e["b"].get("opened") != "typed"]
            state = next((e["b"].get("state") for e in reversed(voice) if e["at"] <= begin), None)
            words = re.sub(r"\[\[.*?\]\]", " ", s["words"]).strip()
            before = max([last] + [at for at in spoke if at < begin])
            last = max(last, end)
            def put(which):
                """The words of each of its lines by `which`, joined, and when the last of them had come."""
                parts, at = [], None
                for line in mine:
                    has = [e for e in told if e["b"]["line"] == line and e["b"].get("words") and which(e["b"])]
                    if has:
                        newest = has[-1]["b"]["words"]
                        first = next(e["at"] for e in has if plain(e["b"]["words"]) == plain(newest))
                        parts.append(newest)
                        at = max(first, at or first)
                return " ".join(parts), None if at is None else at - end
            by = lambda e: (e.get("sound") or {}).get("heard_by")
            verdicts = [e["b"] for e in events if e["t"] == "call/verdict" and e["b"].get("line") in mine]
            ends = [e["b"].get("over") for e in events if e["t"] == "mind/decision" and e["b"].get("cause") == "line" and e["b"].get("cause_id") in mine]
            yield dict(list=list_name, id=case.get("id"), voice=s.get("voice"), at=begin, said=words, kind=kind(s, words, begin - before, state == "speaking", str(case.get("id"))),
                       as_stop=any(v.get("kind") in ("stop", "pause") for v in verdicts), cut="cut" in ends, answered=bool({"cut", "whole"} & set(ends)),
                       lines=len(mine), unknown=any(e["b"].get("words_unknown") for e in told),
                       # The same line as it was told before its end, whoever had read it by then.
                       behind=behind(events, told, mine),
                       ways=[(e["b"]["words"], by(e["b"]) or "?", e["b"].get("again") or ("at its end" if e["b"].get("final") else "at a pause" if e["b"].get("until_us") else "as it grew"))
                             for e in told if e["b"].get("words")] if len(mine) == 1 else [],
                       before=[e["b"]["words"] for e in told if e["b"].get("words") and not e["b"].get("final")] if len(mine) == 1 else [],
                       ends=put(lambda b: b.get("again") != "coming"),
                       parakeet=put(lambda b: by(b) == "parakeet"), nova=put(lambda b: by(b) == "nova"))


def middle(values):
    values = sorted(v for v in values if v is not None)
    return f"{statistics.median(values) / 1000:.2f} s, nine in ten by {values[math.ceil(.9 * len(values)) - 1] / 1000:.2f}" if values else "-"


def show(name, plays, key, of_all):
    """One row. `of_all`: a line it has no words for counts as wrong."""
    have = [p for p in plays if of_all or p[key][0]]
    print(f"\n## {name}: {len(have)} of {len(plays)} played lines")
    print("| kind | lines | every word right | words right | the name, of the calls | right within 0.5 s | after the last sound |\n|---|---:|---:|---:|---:|---:|---|")
    why = collections.Counter()
    for one in sorted({p["kind"] for p in have}) + ["all"]:
        these = [p for p in have if one in (p["kind"], "all")]
        found = [judge(p[key][0], p["said"]) for p in these]
        calls = [f for f, p in zip(found, these) if CALL.match(p["said"])]
        right, there, words = sum(f[0] == "right" for f in found), sum(f[1] for f in found), sum(f[2] for f in found)
        print(f"| {one} | {len(these)} | {right} ({100 * right // max(1, len(these))}) | {100 * there / max(1, words):.1f} | {sum(f[3] for f in calls)} of {len(calls)} | {sum(f[0] == "right" and p[key][1] is not None and p[key][1] <= 500 for f, p in zip(found, these))} | {middle([p[key][1] for p in these])} |")
        if one == "all":
            why.update(f[0] for f in found if f[0] != "right")
    more = collections.Counter()
    for p in have:
        if judge(p[key][0], p["said"])[0] == "more words":
            more[" + ".join(sorted(extra(p[key][0], p["said"]))) + (", heard as two lines or more" if p["lines"] > 1 else "")] += 1
    if more:
        print("the words too many:", "; ".join(f"{k}: {v} lines" for k, v in more.most_common()))
    print("what is wrong:", ", ".join(f"{k} {v}" for k, v in why.most_common()) or "nothing")


def main(arguments):
    loud = "-v" in arguments
    day = arguments[arguments.index("--day") + 1] if "--day" in arguments else None
    paths = [a for a in arguments if a not in ("-v", "--day", day)]
    plays = [p for name, file in sorted(set(lists(paths))) for p in played(name, file)]
    if day:
        plays = [p for p in plays if str(datetime.datetime.fromtimestamp(p["at"] / 1000).date()) == day]
    typed = sum(p["voice"] == TYPED for p in plays)
    plays = [p for p in plays if p["voice"] != TYPED]
    if typed:
        print(typed, "lines were typed and not played: left out")
    if not plays:
        raise SystemExit("no played lines there")
    print(len(plays), "played lines in", len({p["list"] for p in plays}), "lists;", sum(not p["lines"] for p in plays), "with no line at all,",
          sum(p["lines"] > 1 for p in plays), "heard as two or more,", sum(p["unknown"] for p in plays), "where a reader failed")
    show("pai-hear, the words that count", plays, "ends", True)
    show("Parakeet, the first words", plays, "parakeet", False)
    show("Nova, the better words", plays, "nova", False)
    quick = [p for p in plays if p["ends"][0] and not p["nova"][0]]
    more = [p for p in quick if judge(p["ends"][0], p["said"])[0] == "more words" and p["lines"] == 1]
    then = [p for p in more if any(judge(words, p["said"])[0] == "right" for words in p["before"])]
    print(f"\nread by the quick reader alone: {len(quick)} lines, right {sum(judge(p['ends'][0], p['said'])[0] == 'right' for p in quick)}; "
          f"by the good one: {len(plays) - len(quick)}, right {sum(judge(p['ends'][0], p['said'])[0] == 'right' for p in plays if p not in quick)}")
    print(f"of the quick one's, one line each and only words too many: {len(more)}; right at a pause and longer at the end: {len(then)}, too long at the pause already: "
          f"{sum(p not in then and any(judge(w, p['said'])[0] == 'more words' for w in p['before']) for p in more)}, never told before the end: {sum(not p['before'] for p in more)}")
    # A later reading takes an earlier one's place. Only against a reading of the whole of it: what was read half way through isn't wrong.
    turns = collections.Counter()
    for p in plays:
        ways = [(judge(words, p["said"])[0] == "right", len(plain(words)), who, when) for words, who, when in p["ways"]]
        whole = [way for way in ways[:-1] if way[0] or way[1] >= len(plain(p["said"]))]
        if whole:
            last, was = ways[-1], any(way[0] for way in whole)
            turns[("right, and wrong in the end" if was and not last[0] else "wrong, and right in the end" if last[0] and not whole[-1][0] and not was else "the same" , f"the last by {last[2]}, {last[3]}")] += 1
    print("\n| a line read whole more than once | who had the last word | lines |\n|---|---|---:|")
    for (what, who), many in sorted(turns.items()):
        print(f"| {what} | {who} | {many} |")
    pairs = [(p, *p["behind"]) for p in plays if isinstance(p["behind"], tuple)]
    print(f"\nthe quick reader's lines that nobody went on with after the pause: {len(pairs)}, and {sum(p['behind'] == 'unseen' for p in plays)} whose turns aren't in the record, "
          f"{sum(p['behind'] == 'unsure' for p in plays)} where the turns and the length of the speech disagree")
    changed = [(p, a, b) for p, a, b in pairs if plain(a) != plain(b)]
    print(f"changed by what came behind: {len(changed)}")
    for p, a, b in changed:
        (gone, _), (left, more) = gone_of(a, p["said"]), gone_of(b, p["said"])
        # Each as often as it was said: one "stop" of two that comes back is one.
        brought = list((collections.Counter(gone) - collections.Counter(left)).elements())
        print(f"| {p['list']} {p['id']} | {'really said, and only behind it: ' + ' '.join(brought) if brought else 'nothing that was said'} | words nobody said in the end: {more} |")
    calls = [p for p in plays if CALL.match(p["said"])]
    print(f"\nof {len(calls)} calls by name: judged a stop or a wait {sum(p['as_stop'] for p in calls)}, answered aloud {sum(p['answered'] for p in calls)}, that answer broken off {sum(p['cut'] for p in calls)}")
    both = [p for p in plays if p["parakeet"][0] and p["nova"][0]]
    a, b = ([judge(p[k][0], p["said"])[0] == "right" for p in both] for k in ("parakeet", "nova"))
    print(f"\nboth had it, {len(both)}: right both {sum(x and y for x, y in zip(a, b))}, Parakeet alone {sum(x and not y for x, y in zip(a, b))}, Nova alone {sum(y and not x for x, y in zip(a, b))}")
    print("\n| | lines | every word right in the end |\n|---|---:|---:|")
    for by in ("voice", "list"):
        for one in sorted({str(p[by]) for p in plays}):
            these = [p for p in plays if str(p[by]) == one]
            print(f"| {by} {one} | {len(these)} | {sum(judge(p['ends'][0], p['said'])[0] == 'right' for p in these)} |")
    print("\n| wrong in the end | voice | kind | lines | played words lost | others there | first words | better words |\n|---|---|---|---:|---|---:|---|---|")
    for p in plays:
        if judge(p["ends"][0], p["said"])[0] != "right":
            gone, more = lost(p["ends"][0], p["said"])
            said_by = [judge(p[k][0], p["said"])[0] if p[k][0] else "-" for k in ("parakeet", "nova")]
            print(f"| {p['list']} {p['id']} | {p['voice']} | {p['kind']} | {p['lines']} | {gone} | {more} | {said_by[0]} | {said_by[1]} |")
    if loud:
        for p in plays:
            if judge(p["ends"][0], p["said"])[0] != "right":
                print("--", p["list"], p["id"], p["voice"], p["kind"], judge(p["ends"][0], p["said"])[0], "|", p["said"], "->", p["ends"][0], "| first:", p["parakeet"][0])


if __name__ == "__main__":
    main(sys.argv[1:])
