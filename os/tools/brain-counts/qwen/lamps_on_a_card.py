#!/usr/bin/env python3
"""How many seconds of a card does one lamp's hour cost our Qwen, and so how many lamps does a card carry? For any recorded hour, or any head's replay over it. No model is asked and no word printed. (The PM's piece M, 8260816815 on #13392.)

    python3 -B -I lamps_on_a_card.py --record FOLDER --journal FOLDER --from "YYYY-MM-DD HH:MM" --to "YYYY-MM-DD HH:MM" [--bus FILE...] [--save HOUR.json]     a real hour
    python3 -B -I lamps_on_a_card.py --record FOLDER --written HOUR.json --from ... --to ... [--bus FILE...]     a head's replay over that hour
    python3 -B -I lamps_on_a_card.py --lengths FILE.jsonl [--written HOUR.json]     an hour of lengths alone, as Backend plays it
    ... [--card "NAME:WRITES:READS"]... [--share 0.7] [--if "look=20,thought=40,face=5,skill=15"]...
    python3 -B -I lamps_on_a_card.py --test

RECORD: the thinking's `day.*.jsonl`, plain, gzip or xz. JOURNAL: `pai-mind.txt` and `pai-thought.txt` (`journalctl -o short-unix`). BUS: `world/state`, for the moments.
Counted by what stands beside it: which questions are ours by `calls_an_hour.py`, what's written by `written_by_kind.py`. A real hour in which they'd say another number ends with 1.

- **Read anew, three ways:** *a lamp's own text is kept:* the letters behind the longest beginning that a question shares with any of the same lamp's in the 120 s before (`--remembers`), all kinds. *Only what all lamps have alike is kept:* the letters behind the program's own words at its front, as the record says where each piece came from (contract 0.603; a look's and a face's first message, where it never changed). *Nothing kept:* the whole text.
  With 100 lamps on a card it's the middle one to reckon with (Reviewer 6, 8260917351). A record from before 0.603 doesn't say it: such a question is taken as read whole, and counted.
- **Written:** the server's own count, thinking aloud too; the record doesn't have that part. **A replay writes nothing:** each question gets what one of its kind wrote in the real hour on the average, and the table says "reckoned". So a head that asks seldom and thinks longer each time looks too good there. **What a replay never asks, looks, faces, `pai-mind`'s own, or skill questions where the recording can't play them, stands beside it as the real hour had it,** and its row says so; a head with some of its own is counted by them. A replay's record names no pictures: a kind that has none there gets the real hour's, on the average. Questions given up count with nothing written in the real hour, so a replay gets the average over these too.
- **The seconds:** tokens written / WRITES + tokens read anew / READS. 3.7 letters a token. A thought's first picture 475 tokens and each other 80 (Backend, 8246744690: 122,000 for an hour's 1,076; so reckoned, it's 123,000).
- **Lamps:** 3,600 s x `--share` / the seconds of an hour. 0.7 is what Backend would plan with (8259980277).
- **A card:** an instance is two cards (Backend, 8261184551), so one writes 350 and reads 9,000 tokens a second, half of what an instance did on 31 December. *The reading is from one pair of questions; give the measured one by `--card`.*
- **Where a head wins** (the PM, 8260874535): by what the record says began a question. What came of it is told of a real hour alone, as a replay's answers are given to it.
- **If:** that many of a kind an hour, each with the text, the pictures and the writing of this hour's own on the average, and every other kind as it is. *A thought that comes seldom is told more at once, and finds less of its own text kept: that isn't in it.* With `skill=15:6000:0:250` each has 6,000 letters read anew, 0 tokens of pictures and 250 written; a place left empty stays as it is.
- **The moments,** by `world/state` in the second it was asked: **near**, a face near; **in view or heard**, a face further off, or somebody spoke in the last 10 s; **nobody**, neither: they may still be there, turned away."""
import argparse, bisect, collections, json, lzma, os, re, sys, tempfile, time  # noqa: E401
import base64, gzip, pathlib  # noqa: E401

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import calls_an_hour  # noqa: E402
import same_beginning  # noqa: E402
import written_by_kind  # noqa: E402

LETTERS, BIG, SMALL, HEARD_MS, HOLE = 3.7, 475, 80, 10_000, 3
CARDS = [("a card of ours, 1 January", 900.0, 11_000.0)]
A_PLACE, OURS, KEPT = "a place", "ours", ("anew", "unlike", "letters")
MOMENTS = ("somebody near", "in view or heard", "nobody", "not known")
KINDS = {"look": "what it sees", "fits": "whether a skill fits", "face": "how somebody seems"}
LENGTHS = {"skills": "whether a skill fits", "small look": "what it sees", "full thought": "a thought", "face": "how somebody seems"}
R = collections.namedtuple("R", "at kind letters anew unlike pictures new")
Q = collections.namedtuple("Q", "at kind letters anew unlike pictures written thinking gone where")


def kind_of(name):
    found = re.search(r"-(look|fits|face)\b", name)
    return KINDS[found[1]] if found else "a thought" if re.search(r"-\d+$", name) else "another of the thinking's"


def tokens_of_pictures(kind, many):
    return BIG + (many - 1) * SMALL if many and kind == "a thought" else many * SMALL


def shared(one, other):
    """How many letters two texts share from the first one on."""
    low, high = 0, min(len(one), len(other))
    if one[:high] == other[:high]:
        return high
    while high - low > 1:
        middle = (low + high) // 2
        low, high = (middle, high) if one[low:middle] == other[low:middle] else (low, middle)
    return low


def alike(facts):
    """The letters at a question's front that are the program's own words, or None where the record doesn't say."""
    pieces, front = facts.get("from") or [], 0
    if not pieces or pieces[0].get("from") == "not said":
        return None
    for piece in pieces:
        if piece.get("from") != OURS:
            break
        front += piece.get("letters") or 0
    return front


def of_record(folder, since, until, remembers):
    """(each of the thinking's questions, how many had a part that isn't in the record, how many of each kind don't say what all lamps have alike)"""
    parts, asked = {}, []
    for path in sorted(pathlib.Path(folder).glob("day.*.jsonl*")):
        for line in same_beginning.lines(path):
            try:
                row = json.loads(line)
            except ValueError:
                continue
            if row.get("what") == "part":
                parts[row["is"]] = row.get("text") or ""
            elif row.get("what") == "asked" and row.get("by") == "stream" and since - remembers <= (row.get("at_ms") or 0) / 1000 < until:
                asked.append((row["at_ms"] / 1000, str(row.get("id")), row.get("facts") or {}, (row.get("words") or {}).get("messages") or []))
    if not any(at >= since for at, *_ in asked):
        sys.exit("no question of the thinking's in that stretch of the record: no count")

    def text(content):
        if isinstance(content, dict):
            return parts[content["part"]] if "part" in content else content.get("text") or ""
        return content or "" if isinstance(content, str) or not content else "\n".join(map(text, content))
    lately, found, first, fronts, missing = collections.deque(), [], collections.defaultdict(set), {}, 0
    for at, name, facts, messages in sorted(asked, key=lambda one: one[0]):
        try:
            texts = [text(one.get("content")) for one in messages]
        except KeyError:
            missing += at >= since
            continue
        page, kind = "\0".join(texts), kind_of(name)
        while lately and at - lately[0][0] > remembers:
            lately.popleft()
        # A second question goes on from the first of its name, and only that one says where its text came from.
        front = alike(facts)
        front = fronts.get(name) if front is None and facts.get("round") == 2 else front
        fronts[name] = front
        if at >= since:
            first[kind].add(texts[0] if len(texts) > 1 else None)
            found.append((R(at, kind, len(page), len(page) - max((shared(page, one) for _, one in lately), default=0), None, tokens_of_pictures(kind, len(facts.get("pictures") or [])), facts.get("new")), front, len(texts[0]) if texts else 0))
        lately.append((at, page))
    out, unsaid = [], collections.Counter()
    for one, front, opening in found:
        if front is None and one.kind in (KINDS["look"], KINDS["face"]) and len(first[one.kind]) == 1 and None not in first[one.kind]:
            front = opening
        unsaid[one.kind] += front is None
        out.append(one._replace(unlike=one.letters - (front or 0)))
    return out, missing, +unsaid


def of_journal(folder, since, until):
    """[(at s, kind, letters, written, thinking, given up, tokens of its pictures)] of our Qwen's questions."""
    ours, out = collections.defaultdict(collections.Counter), []
    for name in ("pai-mind.txt", "pai-thought.txt"):
        with open(os.path.join(folder, name), errors="replace") as lines:
            for line in lines:
                m = written_by_kind.ASK.search(line)
                if not m:
                    continue
                rest, number = m[4], written_by_kind.number
                by = re.search(r"\bby (\S+)", rest)
                at = float(line.split(" ", 1)[0]) - int(m[2] or number(r"whole at (\d+) ms", rest)) / 1000
                if not since <= at < until:
                    continue
                mine = bool(by) and "qwen" in by[1].lower()
                if by:
                    ours[m[3]][mine] += 1
                if mine or m[1] and not by:
                    # The bytes of its pictures, as they are sent, are in the sizes too. One of 800 has some 73,000 of them, one of 320 some 19,000.
                    shown = number(r", pictures (\d+) bytes", line)
                    told = sum(number(name + r" (\d+)", line) for name in ("told", "functions", "lines")) - shown
                    pictures = 0 if not shown else SMALL if shown < 40_000 else BIG * max(1, round(shown / 73_000))
                    out.append((at, m[3], told, number(r"(\d+) in the answer", rest), number(r"(\d+) of it thinking", rest), not mine, pictures))
    return [one for one in out if not one[5] or ours[one[1]][True] > ours[one[1]][False]]


def moments(files, since, until):
    """{second: moment}, by the world."""
    out = {}
    for name in files:
        with open(name, "rb") as plain:
            first = plain.read(6)
        with (gzip.open if first[:2] == b"\x1f\x8b" else lzma.open if first == b"\xfd7zXZ\0" else open)(name, "rt", errors="replace") as lines:
            try:
                for line in lines:
                    if '"world/state"' not in line[:600]:
                        continue
                    try:
                        r = json.loads(line)
                        at, world = (r["at"], r["b"]) if "b" in r else (r["header"]["at_unix_ms"], json.loads(base64.b64decode(r["payload_b64"])))
                    except (ValueError, KeyError):
                        continue
                    if since <= at / 1000 < until:
                        people = world.get("people") or []
                        heard = (world.get("heard") or {}).get("spoke_ms_ago")
                        now = 0 if any(one.get("near") for one in people) else 1 if world.get("people_in_view") or heard is not None and heard <= HEARD_MS else 2
                        out[int(at // 1000)] = min(now, out.get(int(at // 1000), 2))
            except EOFError:        # One still being written.
                pass
    return out


def where(seconds, at):
    return next((MOMENTS[seconds[int(at) - k]] for k in range(HOLE) if int(at) - k in seconds), MOMENTS[3])


def real(journal, record, seconds):
    """The journal's questions, each with its text from the record: the nearest of its kind within 2 s, each used once."""
    by_kind, out, none = collections.defaultdict(list), [], collections.Counter()
    for one in record:
        by_kind[one.kind].append([one.at, one, False])
    for at, kind, told, written, thinking, gone, shown in sorted(journal):
        its = by_kind.get(kind, [])
        begin = bisect.bisect_left(its, at - 2, key=lambda one: one[0])
        near = [one for one in its[begin:begin + 20] if abs(one[0] - at) <= 2 and not one[2]]
        if near:
            best = min(near, key=lambda one: abs(one[0] - at))
            best[2] = True
            letters, anew, unlike, pictures = best[1][2:6]
        else:
            none[kind] += 1
            letters, anew, unlike, pictures = told, told, told, shown
        out.append(Q(at, kind, letters, anew, unlike, pictures, written, thinking, gone, where(seconds, at)))
    return out, none


def reckoned(record, hour, minutes, seconds):
    """A replay's questions with what one of each kind wrote in the real hour, and the kinds it never asks, as they were in it."""
    out, none, part = [], collections.Counter(), minutes / hour["minutes"]
    for at, kind, letters, anew, unlike, pictures, _ in record:
        its = hour["kinds"].get(kind)
        if not its:
            none[kind] += 1
        out.append(Q(at, kind, letters, anew, unlike, pictures, its["written"] / its["n"] if its else 0, 0, False, where(seconds, at)))
    asked = {one.kind for one in record}
    shown = {one.kind for one in record if one.pictures}
    out = [q if q.kind in shown or q.kind not in hour["kinds"] else q._replace(pictures=hour["kinds"][q.kind]["pictures"] / hour["kinds"][q.kind]["n"]) for q in out]
    beside = [kind for kind in hour["kinds"] if kind not in asked]
    for kind in beside:
        its = hour["kinds"][kind]
        if "by moment" not in its:
            sys.exit("the real hour is of an older script: --save it anew, please")
        places = [place for place, n in its["by moment"].items() for _ in range(round(n * part))] or [next(iter(its["by moment"]))]
        each = {name: its[name] * part / len(places) for name in ("letters", "anew", "unlike", "pictures", "written")}
        out += [Q(at=0, kind=kind, thinking=0, gone=False, where=place, **each) for place in places]
    return out, none, beside


def of_lengths(path, hour, remembers):
    out, none = [], collections.Counter()
    for line in pathlib.Path(path).read_text().splitlines():
        r = json.loads(line)
        kind = LENGTHS.get(r["kind"], r["kind"])
        same = r.get("same_as_an_earlier_one")
        if same is None:
            same = (r.get("same_as_the_last_of_its_kind") or 0) if (r.get("seconds_since_that") or 0) <= remembers else 0
        its = (hour or {"kinds": {}})["kinds"].get(kind)
        written = its["written each"] if its else r.get("tokens_out") or (r.get("letters_out") or 0) / LETTERS
        if not its and not r.get("tokens_out") and kind == "whether a skill fits":
            none["whether a skill fits, its thinking aloud"] += 1
        out.append(Q(r["s"], kind, r["letters_in"], r["letters_in"] - same, r["letters_in"], tokens_of_pictures(kind, r.get("pictures") or 0), written, 0, False, MOMENTS[3]))
    return out, none


def cost(questions, writes, reads, kept="anew"):
    letters = sum(getattr(q, kept) for q in questions)
    written = sum(q.written for q in questions)
    pictures = sum(q.pictures for q in questions)
    return written / writes + (letters / LETTERS + pictures) / reads


def hour_of(questions, minutes, record):
    kinds, had = {}, {one.kind for one in record}
    for kind in sorted({q.kind for q in questions}):
        its = [q for q in questions if q.kind == kind]
        whole = [q for q in its if not q.gone]
        kinds[kind] = {"n": len(its), "letters": sum(q.letters for q in its), "anew": sum(q.anew for q in its), "unlike": sum(q.unlike for q in its), "written": sum(q.written for q in its), "pictures": sum(q.pictures for q in its), "by moment": collections.Counter(q.where for q in its), "written each": sum(q.written for q in whole) / max(1, len(whole)), "in the record": kind in had}
    return {"minutes": minutes, "kinds": kinds}


def won(record, folder=None, since=0, until=0):
    """[(what, how many, of how many)]: questions begun by a place it takes for new, and those that brought nothing."""
    looks, thoughts, behind, skills, by = [one for one in record if one.kind == KINDS["look"]], 0, 0, 0, None
    for one in sorted(record):
        if one.kind == "a thought" and one.new:
            thoughts, by = thoughts + 1, one.new
        elif one.kind == KINDS["fits"]:
            skills, behind = skills + 1, behind + (by == A_PLACE)
    out = [("looks at a place \"never seen\"", sum(one.new == "never seen" for one in looks), len(looks)),
           ("thoughts begun by such a place", sum(one.kind == "a thought" and one.new == A_PLACE for one in record), thoughts), ("skill questions behind these", behind, skills)]
    if folder and list(pathlib.Path(folder).glob("day.*.jsonl")):
        seen, _, done = calls_an_hour.of_record(folder, since, until)
        out += [("looks that said \"nothing changed\"", seen["the same"], sum(seen.values())), ("thoughts that ended with nothing done", done["without an act"], sum(done.values()))]
    return out


def show(questions, minutes, cards, share, seconds=None, beside=(), none=None, missing=0, replay=False, unsaid=None, wins=(), out=print):
    writes, reads = cards[0][1:]

    def line(name, its, took):
        n = len(its)
        anew, unlike = (sum(getattr(q, how) for q in its) for how in KEPT[:2])
        out(f"| {name} | {took} | {n:,.0f} | {anew / max(n, 1):,.0f} · {unlike / max(n, 1):,.0f} | {(anew / LETTERS):,.0f} · {(unlike / LETTERS):,.0f} | {sum(q.pictures for q in its):,.0f} | {sum(q.written for q in its):,.0f} | **{cost(its, writes, reads, 'anew'):,.0f} · {cost(its, writes, reads, 'unlike'):,.0f}** |")

    def head(first, second):
        out(f"\n| {first} | {second} | questions | letters read anew, each | all, in tokens | pictures, tokens | tokens written{', reckoned' if replay else ''} | **seconds of a card** |\n|---|---:|---:|---:|---:|---:|---:|---:|")
    out(f"{minutes:.0f} minutes; a card writes {writes:,.0f} tokens a second and reads {reads:,.0f}. Where two numbers stand: a lamp's own text is kept for two minutes · only what all lamps have alike is kept")
    if seconds is not None:
        head("by moment", "minutes")
        told = collections.Counter(seconds.values())
        for k, name in enumerate(MOMENTS):
            its = [q for q in questions if q.where == name]
            if its or k < 3:
                line(name, its, f"{told[k] / 60:.0f}" if k < 3 else "-")
    head("by question", "of them given up")
    for kind, _ in collections.Counter(q.kind for q in questions).most_common():
        its = [q for q in questions if q.kind == kind]
        line(kind + (", *as in the real hour*" if kind in beside else ""), its, sum(q.gone for q in its))
    line("**all**", questions, sum(q.gone for q in questions))
    if wins:
        out("\n| where a head wins | how many | of |\n|---|---:|---:|")
        for what, n, of in wins:
            out(f"| {what} | {n} | {of} |")
    out("\n| a card | tokens a second: written, read | seconds of it for an hour: own text kept · only what's alike · nothing | **lamps on it, the same three** |\n|---|---:|---:|---:|")
    lamps = []
    for name, writes, reads in cards:
        three = [cost(questions, writes, reads, kept) * 60 / minutes for kept in KEPT]
        lamps.append([3600 * share / one if one else 0 for one in three])
        out(f"| {name} | {writes:,.0f}, {reads:,.0f} | {' · '.join(f'{one:,.0f}' for one in three)} | **{' · '.join(f'{one:,.0f}' for one in lamps[-1])}** |")
    out(f"\n*Each lamp as busy as this one, a card full to {100 * share:.0f} of 100.*")
    for kind, n in (none or {}).items():
        out(f"- {n} of \"{kind}\": " + ("nothing says what was written there, taken as none: **the seconds are too few**" if replay or seconds is None else "no text in the record, taken as read whole"))
    for kind, n in (unsaid or {}).items():
        out(f"- {n} of \"{kind}\" don't say what all lamps have alike in them: taken as read whole there")
    if missing:
        out(f"- {missing} left out, as a part of theirs isn't in the record: **the seconds are too few**")
    gone = [q for q in questions if q.gone]
    if gone:
        out(f"- {len(gone)} given up: what the server wrote for them is told nowhere and isn't in the sum")
    return lamps


SHORT = {"look": KINDS["look"], "skill": KINDS["fits"], "face": KINDS["face"], "thought": "a thought", "place": "where a thing is", "page": "the day so far"}


def as_wanted(told):
    """`skill=15` or `skill=15:6000:0:250`: how many an hour, and if told each one's letters, tokens of pictures and tokens written."""
    out = {}
    for one in told.split(","):
        kind, _, rest = one.partition("=")
        numbers = [float(part) if part else None for part in rest.split(":")]
        if kind not in SHORT or numbers[0] is None or len(numbers) > 4:
            sys.exit(f"{one}: not like skill=15 or skill=15:6000:0:250")
        out[SHORT[kind]] = (numbers + [None] * 3)[:4]
    return out


def were_it(questions, minutes, wanted):
    """The same hour with so many of each kind that is named: one row for all of a kind, as large as they would be together."""
    out = [q for q in questions if q.kind not in wanted]
    for kind, (many, *forced) in wanted.items():
        its = [q for q in questions if q.kind == kind]
        whole = [q for q in its if not q.gone]
        if not whole:
            sys.exit(f"none of \"{kind}\" in this hour: no telling what so many of them would cost")
        part = lambda name, of: many * minutes / 60 * sum(getattr(q, name) for q in of) / len(of)  # noqa: B023, E731
        out.append(its[0]._replace(gone=False, written=part("written", whole), **{name: part(name, its) for name in ("letters", "anew", "unlike", "pictures")}))
        letters, pictures, wrote = [None if one is None else one * many * minutes / 60 for one in forced] or [None] * 3
        change = {} if letters is None else dict.fromkeys(("letters", "anew", "unlike"), letters)
        change |= {name: one for name, one in (("pictures", pictures), ("written", wrote)) if one is not None}
        out[-1] = out[-1]._replace(**change)
    return out


def show_if(questions, minutes, cards, share, wanted, out=print):
    its = were_it(questions, minutes, wanted)
    out("\n**If it were " + ", ".join(f"{many:g} of \"{kind}\"" + "".join(f", {one:,.0f} {what}" for one, what in zip(forced, ("letters", "tokens of pictures", "written")) if one is not None) for kind, (many, *forced) in wanted.items()) + " an hour, whatever isn't named each as here, and all else as it is**\n")
    out("| by question | how many | in tokens: own text kept · only what's alike | pictures, tokens | written | **seconds of a card: reading · writing** |\n|---|---:|---:|---:|---:|---:|")
    _, writes, reads = cards[0]
    many_of = collections.Counter(q.kind for q in questions)
    for kind in sorted({q.kind for q in its}, key=lambda kind: -cost([q for q in its if q.kind == kind], writes, reads, "unlike")):
        row = [q for q in its if q.kind == kind]
        n = wanted[kind][0] if kind in wanted else many_of[kind] * 60 / minutes
        anew, unlike, pictures, written = (sum(getattr(q, name) for q in row) * 60 / minutes for name in ("anew", "unlike", "pictures", "written"))
        out(f"| {kind} | {n:,.0f} | {anew / LETTERS:,.0f} · {unlike / LETTERS:,.0f} | {pictures:,.0f} | {written:,.0f} | **{(unlike / LETTERS + pictures) / reads:,.1f} · {written / writes:,.1f}** |")
    out("\n*Reading there is with only what's alike kept.*\n")
    out("| a card | tokens a second: written, read | seconds of it for an hour: own text kept · only what's alike · nothing | **lamps on it, the same three** |\n|---|---:|---:|---:|")
    lamps = []
    for name, writes, reads in cards:
        three = [cost(its, writes, reads, kept) * 60 / minutes for kept in KEPT]
        lamps.append([3600 * share / one for one in three])
        out(f"| {name} | {writes:,.0f}, {reads:,.0f} | {' · '.join(f'{one:,.0f}' for one in three)} | **{' · '.join(f'{one:,.0f}' for one in lamps[-1])}** |")
    return lamps


def agrees(journal, folder, since, until):
    """What the two counts beside this one say of the same hour; another number ends it."""
    _, _, n, _ = calls_an_hour.table(folder, None, since, until, "qwen", lambda *_: None)
    written = sum(it["written"] for it in written_by_kind.count(folder, since, until).values())
    mine = (len(journal), sum(one[3] for one in journal))
    if mine != (sum(n.values()), written):
        sys.exit(f"another number than calls_an_hour.py and written_by_kind.py: {mine} for {(sum(n.values()), written)}")


def test():
    assert shared("abcdef", "abcxef") == 3 and shared("abc", "abcdef") == 3 and shared("", "a") == 0 and shared("xa", "ya") == 0
    ask = "{} lamp pai-x[1]: pai-mind: an ask{}: {}, told {} bytes, functions 0, lines 9{}\n"
    by = "; 9 tokens, 0 known from before, {} in the answer; headers at 5 ms, begun at 5 ms, whole at 1000 ms; by {} (x); first piece at 500 ms; {} of it thinking"
    qwen, said = "qwen/qwen4-35b-a3b", []
    with tempfile.TemporaryDirectory() as folder:
        with open(folder + "/pai-thought.txt", "w") as file:
            file.write(ask.format(1011.0, "", "a thought", 370, by.format(140, qwen, 0)) + ask.format(1021.1, "", "whether a skill fits", 740, by.format(700, qwen, 600))
                       + ask.format(1031.0, "", "a thought", 740, by.format(140, qwen, 0)) + ask.format(1041.0, " was given up at 1000 ms, without a word yet", "a thought", 99, "")
                       + ask.format(9000.0, "", "a thought", 99, by.format(140, qwen, 0)))
        with open(folder + "/pai-mind.txt", "w") as file:
            file.write(ask.format(1012.0, "", "whose words they are", 146_360, by.format(70, qwen, 0)).replace("lines 9;", "lines 10, pictures 146000 bytes;") + ask.format(1013.0, "", "the talk", 999, by.format(99, "deepseek-flash", 0)) + ask.format(1014.0, " was given up at 9 ms", "the talk", 9, ""))
        row = lambda at, name, told, **more: json.dumps({"by": "stream", "what": "asked", "id": name, "at_ms": at, "facts": {"round": 1, "pictures": [1] if name == "boot-1-1" else [], **more}, "words": {"messages": told}}) + "\n"  # noqa: E731
        with open(folder + "/day.1.jsonl", "w") as file:
            file.write(json.dumps({"what": "part", "is": "p1", "text": "a" * 300}) + "\n")
            file.write(row(1010_000, "boot-1-1", [{"content": {"part": "p1"}}, {"content": "b" * 60}], new=A_PLACE, **{"from": [{"from": "ours", "letters": 200}, {"from": "memory", "letters": 160}, {"from": "ours", "letters": 9}]}))
            file.write(row(1020_000, "boot-1-1-fits", [{"content": {"part": "p1"}}, {"content": "c" * 439}], **{"from": [{"from": "ours", "letters": 100}, {"from": "memory", "letters": 640}]}) + row(1020_500, "boot-1-1-fits", [{"content": {"part": "p1"}}, {"content": "c" * 439}, {"content": "d" * 10}], round=2))
            file.write(row(1030_000, "boot-1-2", [{"content": {"part": "p1"}}, {"content": "b" * 439}], new="line") + row(1030_100, "boot-1-3", [{"content": {"part": "lost"}}]) + "half a li")
        with open(folder + "/bus.jsonl", "w") as file:
            for second in range(1000, 1060):
                world = {"people": [{"near": second < 1015}] if second < 1025 else [], "people_in_view": second < 1025, "heard": {"spoke_ms_ago": 9_000 if second < 1035 else 11_000}}
                file.write(json.dumps({"t": "world/state", "at": second * 1000, "b": world}) + "\n" if second % 2 else json.dumps({"header": {"topic": "world/state", "at_unix_ms": second * 1000}, "payload_b64": base64.b64encode(json.dumps(world).encode()).decode()}) + "\n")
        record, missing, unsaid = of_record(folder, 1000, 1060, 120)
        # The thought's second one shares the part and as much of what stands behind it; the skill's second question goes on from its first.
        assert missing == 1 and unsaid == {"a thought": 1} and [one[1:] for one in record] == [
            ("a thought", 361, 361, 161, 475, A_PLACE), ("whether a skill fits", 740, 439, 640, 0, None), ("whether a skill fits", 751, 11, 651, 0, None), ("a thought", 740, 379, 740, 0, "line")], (record, unsaid)
        assert of_record(folder, 1000, 1060, 5)[0][3].anew == 740
        assert won(record) == [("looks at a place \"never seen\"", 0, 0), ("thoughts begun by such a place", 1, 2), ("skill questions behind these", 2, 2)] and won(record, folder, 1000, 1060)[4][1:] == (3, 3), won(record, folder, 1000, 1060)
        assert alike({"from": [{"from": "not said", "letters": 5}]}) is None and alike({"from": [{"from": "memory", "letters": 5}]}) == 0
        seconds = moments([folder + "/bus.jsonl"], 1000, 1060)
        assert collections.Counter(seconds.values()) == {0: 15, 1: 20, 2: 25}
        journal = of_journal(folder, 1000, 1060)
        agrees(journal, folder, 1000, 1060)
        questions, none = real(journal, record, seconds)
        assert none == {"whose words they are": 1, "a thought": 1} and [(q.kind, q.anew, q.where) for q in questions] == [
            ("a thought", 361, MOMENTS[0]), ("whose words they are", 370, MOMENTS[0]), ("whether a skill fits", 439, MOMENTS[1]), ("a thought", 379, MOMENTS[1]), ("a thought", 108, MOMENTS[2])], (none, questions)
        lamps = show(questions, 1, [("a", 700, 17500), ("b", 1400, 35000)], 0.7, seconds, (), none, missing, unsaid=unsaid, wins=won(record), out=said.append)
        # 1,050 tokens written are 1.5 s; read anew 1,649 letters, one picture of a thought and two of 800, some 0.05 s; a minute of it, so sixty times that an hour.
        assert abs(cost(questions, 700, 17500) - (1.5 + (1657 / 3.7 + 475 + 950) / 17500)) < 1e-9 and abs(lamps[1][0] - 2 * lamps[0][0]) < 1e-9 and lamps[0][2] < lamps[0][1] < lamps[0][0]
        assert abs(lamps[0][0] - 3600 * 0.7 / 60 / cost(questions, 700, 17500)) < 1e-9
        assert any(one.startswith("| **all** | 1 | 5 |") for one in said) and any("1 left out" in one for one in said), said
        # As many as there are cost as much as there is, but for the writing of the one given up; half as many skill questions spare half of theirs, and all else stays.
        same = were_it(questions, 1, as_wanted("skill=60"))
        assert abs(cost(same, 700, 17500) - cost(questions, 700, 17500)) < 1e-9
        half = were_it(questions, 1, as_wanted("skill=30,thought=180"))
        assert sum(q.written for q in half) == 350 + 140 * 3 + 70 and abs(sum(q.anew for q in half) - (439 / 2 + 361 + 379 + 108 + 370)) < 1e-9, half
        told = [q for q in were_it(questions, 1, as_wanted("skill=30:6000::250")) if q.kind == "whether a skill fits"]
        assert [(q.letters, q.anew, q.unlike, q.pictures, q.written) for q in told] == [(3000, 3000, 3000, 0, 125)]
        assert show_if(questions, 1, [("a", 700, 17500)], 0.7, as_wanted("skill=30"), out=said.append)[0][0] > lamps[0][0]
        # The same record as a replay: each kind gets its real mean, and pai-mind's stands beside it as it was.
        hour = json.loads(json.dumps(hour_of(questions, 1, record)))
        again, unknown, beside = reckoned(record, hour, 1, seconds)
        assert not unknown and beside == ["whose words they are"] and again[-1][2:] == (370, 370, 370, 950, 70, 0, False, MOMENTS[0]) and abs(sum(q.written for q in again) - (140 * 2 / 3 * 2 + 700 * 2 + 70)) < 1e-9, (beside, again)
        # Two looks of the real hour stand beside a replay that asks none, where they were, and cost what they cost; a head with one of its own is counted by that one.
        looks = [Q(1002, KINDS["look"], 1300, 30, 1300, 160, 130, 0, False, MOMENTS[0]), Q(1050, KINDS["look"], 1300, 40, 1300, 160, 132, 0, False, MOMENTS[2])]
        with_looks = json.loads(json.dumps(hour_of(questions + looks, 1, record + [R(1002, KINDS["look"], 1300, 30, 1300, 160, None)])))
        borrowed, _, beside = reckoned(record, with_looks, 1, seconds)
        assert beside == [KINDS["look"], "whose words they are"] and [q.where for q in borrowed if q.kind == KINDS["look"]] == [MOMENTS[0], MOMENTS[2]]
        for kept in KEPT:
            assert abs(cost(borrowed, 700, 17500, kept) - cost(again, 700, 17500, kept) - cost(looks, 700, 17500, kept)) < 1e-9
        # A replay whose record names no picture has the real hour's; one with no skill question at all has the real hour's beside it.
        blind, _, beside = reckoned([one._replace(pictures=0) for one in record if one.kind == "a thought"], hour, 1, seconds)
        assert abs(sum(q.pictures for q in blind if q.kind == "a thought") - 475 * 2 / 3) < 1e-9 and "whether a skill fits" in beside
        own, _, beside = reckoned(record + [R(1002, KINDS["look"], 1300, 30, 1300, 160, None)], with_looks, 1, seconds)
        assert beside == ["whose words they are"] and sum(q.kind == KINDS["look"] for q in own) == 1
        # Half the questions, half the writing; one that no real hour had is named.
        fewer, _, _ = reckoned(record[:2], hour, 1, seconds)
        assert abs(sum(q.written for q in fewer) - (140 * 2 / 3 + 700 + 70)) < 1e-9 and reckoned([R(1001, "another", 9, 9, 9, 0, None)], hour, 1, {})[1] == {"another": 1}
        with open(folder + "/hour.jsonl", "w") as file:
            file.write(json.dumps({"s": 1, "kind": "skills", "letters_in": 740, "same_as_the_last_of_its_kind": 300, "seconds_since_that": 5, "pictures": 0, "letters_out": 37}) + "\n")
            file.write(json.dumps({"s": 2, "kind": "mind: x", "letters_in": 740, "same_as_an_earlier_one": 700, "same_as_the_last_of_its_kind": 0, "tokens_out": 5}) + "\n")
        lengths, unsaid = of_lengths(folder + "/hour.jsonl", None, 120)
        assert [(q.anew, q.written) for q in lengths] == [(440, 10), (40, 5)] and sum(unsaid.values()) == 1 and of_lengths(folder + "/hour.jsonl", hour, 120)[0][0].written == 700
        # Seen red: a question more in this count than in those beside it.
        try:
            agrees(journal[:-1], folder, 1000, 1060)
        except SystemExit:
            pass
        else:
            raise AssertionError("another number wasn't seen")
    print("test: green")


def main():
    a = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    for name in ("record", "journal", "from", "to", "save", "written", "lengths"):
        a.add_argument("--" + name)
    a.add_argument("--bus", nargs="+", default=[])
    a.add_argument("--if", action="append", default=[])
    a.add_argument("--card", action="append", default=[])
    a.add_argument("--share", type=float, default=0.7)
    a.add_argument("--remembers", type=float, default=120)
    a.add_argument("--test", action="store_true")
    a = a.parse_args()
    if a.test:
        return test()
    cards = CARDS + [(name, float(writes), float(reads)) for name, writes, reads in (one.rsplit(":", 2) for one in a.card)]
    wanted = [as_wanted(one) for one in vars(a)["if"]]
    hour = json.loads(pathlib.Path(a.written).read_text()) if a.written else None
    if a.lengths:
        questions, none = of_lengths(a.lengths, hour, a.remembers)
        show(questions, 60, cards, a.share, none=none, replay=bool(hour))
        for one in wanted:
            show_if(questions, 60, cards, a.share, one)
        return None
    if not a.record or not (a.journal or hour) or not vars(a)["from"] or not a.to:
        sys.exit("--record, --from, --to and one of --journal and --written, please")
    since, until = (time.mktime(time.strptime(one, "%Y-%m-%d %H:%M")) for one in (vars(a)["from"], a.to))
    minutes = (until - since) / 60
    seconds = moments(a.bus, since, until) if a.bus else {}
    if a.bus and not seconds:
        sys.exit("no world/state in that stretch: no count by moment")
    record, missing, unsaid = of_record(a.record, since, until, a.remembers)
    if a.journal:
        journal = of_journal(a.journal, since, until)
        agrees(journal, a.journal, since, until)
        questions, none = real(journal, record, seconds)
        if a.save:
            pathlib.Path(a.save).write_text(json.dumps(hour_of(questions, minutes, record), indent=1) + "\n")
        show(questions, minutes, cards, a.share, seconds, (), none, missing, unsaid=unsaid, wins=won(record, a.record, since, until))
    else:
        questions, none, beside = reckoned(record, hour, minutes, seconds)
        show(questions, minutes, cards, a.share, seconds, beside, none, missing, replay=True, unsaid=unsaid, wins=won(record))
    for one in wanted:
        show_if(questions, minutes, cards, a.share, one)
    return None


if __name__ == "__main__":
    sys.exit(main())
