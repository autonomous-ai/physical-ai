#!/usr/bin/env python3
"""Fewer questions to our Qwen, and nothing new lost: checks 2 and 3 of the PM's five (#13331, 8248941107). Does each new thing of an hour stand in the text of a thought, and does none stand there twice as new? No model; numbers alone, no word printed.

    python3 -B -I nothing_is_lost.py RECORD --day YYYY-MM-DD --from HH:MM --to HH:MM --bus FILE... [--each FILE]
    python3 -B -I nothing_is_lost.py --test

RECORD: the folder of the thinking's `day.*.jsonl`. FILES: `hearing/line` and `world/events`, packed or not, either row form; other topics are passed over. --each writes the missing ones with their clock to a file: it stays beside the record.

**New things:**
- **a find:** a look that ended whole and said that a thing or somebody was different (`changed: yes`); the same with only what they do; and a first look at a place, which has nothing to be held against.
- **a line:** `hearing/line`, ended, with words in it. The ear tells a line again when it has read it better: that's one line. Where a thought began between the two readings, the other words are a new thing of their own; where none did, the better reading takes the first one's place, as in the thinking.
- **an event:** each of `world/events`. What the ear says of a voice going on and pausing, and `outcome`, are told in another form or by the line itself: they stand apart and in no sum.

**Where it stands,** in the text a thought was asked with (causes `clock` and `change`):
- **as new:** in the last message, under "Events since", "Heard since" or "What has happened since". A line by its id, else by its words; an event by its name and second; a find by its own words and time.
- **as known:** in the messages before that, in the stretch of time it belongs to.
- **as a picture:** a first look alone. The program tells it in words only where no thought has been shown the place itself since (`tells_what_looks_saw`). It counts where a whole thought had that very picture, or one taken within a second of it. One with later pictures only is "not told": whether the head still looked there isn't in the record, so check 2 stays open for these and says how many.
A thought counts where it ended whole. What stood only in one that was broken off or failed is told apart: nobody has thought about it. So is what came after the last whole thought: not due yet.

**Check 2 is held** where nothing is missing, nor only in an unfinished one. **Check 3** where nothing stands as new in two thoughts that ended whole.
Of two new things that a row could mean, it means the one no thought has had yet.
**What it can't see:** whether a find of the look was right; a thing told in quite other words counts as missing."""
import argparse, base64, bisect, collections, datetime, glob, gzip, json, lzma, os, re, sys, tempfile

ZONE = datetime.timezone(datetime.timedelta(hours=7))
NEWS = ("Events since the last moment", "Heard since the last moment", "What has happened since", "A line you were told before")
APART = ("paused", "talking", "talking_over", "outcome")
AGO = re.compile(r"^  - (\d+) (s|min|h) ago[:,] (.*)$")
BLOCK = re.compile(r"^At (\d\d):(\d\d) on \w+ (\d+) (\w+) (\d{4})")
LEFT_OUT = re.compile(r"\((\d+) (?:more|earlier), not told\)")
KINDS = ("a find: a thing, or who is there", "a find: only what they do", "a first look at a place", "a line with words", "a line read anew, in other words", "an event")


def norm(text):
    return " ".join(re.findall(r"\w+", str(text).lower()))


def opened(path):
    with open(path, "rb") as f:
        first = f.read(6)
    how = gzip.open if first[:2] == b"\x1f\x8b" else lzma.open if first == b"\xfd7zXZ\x00" else open
    return how(path, "rt", encoding="utf-8", errors="replace")


def rows(path):
    with opened(path) as lines:
        try:
            for line in lines:
                try:
                    yield json.loads(line)
                except ValueError:
                    continue
        except EOFError:
            print(f"{os.path.basename(path)}: without its end, read as far as it goes")


def bus(paths, topics):
    for path in paths:
        for r in rows(path):
            if "header" in r:
                if r["header"].get("topic") in topics:
                    yield r["header"]["topic"], r["header"]["at_unix_ms"], json.loads(base64.b64decode(r["payload_b64"]))
            elif r.get("t") in topics:
                yield r["t"], r["at"], r["b"]


def parts_of(answer):
    """(kind, what it must say) of a look's answer; None where it found nothing."""
    says = {k.lower(): v.strip(' "*') for k, v in re.findall(r"(?m)^\W*(changed|thing|who|doing|seen)\W*:[ \t]*(.*)$", answer)}
    real = lambda k: says.get(k, "") and not re.match(r"(?i)no(ne|thing|body)?\b[\s.]*$|no\b[,;.]", says[k])
    if "changed" not in says:
        return (KINDS[2], norm(says["seen"])[:60]) if says.get("seen") else None
    if not says["changed"].lower().startswith("yes"):
        return None
    for k in ("thing", "who"):
        if real(k):
            return KINDS[0], norm(re.sub(r"(?i)^(new|gone|moved|came|left)\b\W*", "", says[k]))[:60]
    return (KINDS[1], norm(says["doing"])[:60]) if real("doing") else None


def record(folder):
    paths = sorted(glob.glob(os.path.join(folder, "day.*.jsonl*")))
    if not paths:
        sys.exit("no day.*.jsonl in that folder: NOT COUNTED")
    parts, asked, answered = {}, {}, {}
    for path in paths:
        for r in rows(path):
            what, name = r.get("what"), str(r.get("id"))
            if what == "part":
                parts[r["is"]] = r["text"]
            elif what == "asked" and r.get("by", "stream") == "stream" and name not in asked:
                asked[name] = r
            elif what == "answered":
                answered[name] = r

    def told(c):
        if isinstance(c, str):
            return c
        if isinstance(c, list):
            return "\n".join(told(x) for x in c)
        if isinstance(c, dict):
            return parts.get(c["part"], "") if "part" in c else str(c.get("text") or "")
        return ""
    looks, thoughts = [], []
    for name, r in asked.items():
        a = answered.get(name)
        whole = bool(a) and (a.get("facts") or {}).get("ended") == "whole"
        if name.endswith("-look"):
            if whole:
                looks.append((r["at_ms"], a["at_ms"], str((a.get("words") or {}).get("text") or ""), max(r["facts"].get("pictures") or [0])))
        elif (r.get("facts") or {}).get("cause") in ("clock", "change"):
            thoughts.append((r["at_ms"], whole, [told(m.get("content")) for m in (r.get("words") or {}).get("messages") or []], r["facts"].get("pictures") or []))
    return sorted(looks), sorted(thoughts, key=lambda t: t[0])


def news_of(text, asked):
    """[(earliest ms, latest ms, what it says)] of the last message's rows of news"""
    out, under = [], False
    for line in text.split("\n"):
        if not line.startswith("  "):
            under = line.startswith(NEWS)
        elif under and (m := AGO.match(line)):
            size = {"s": 1, "min": 60, "h": 3600}[m[2]] * 1000
            out.append((asked - (int(m[1]) + 1) * size - 500, asked - int(m[1]) * size + 500, re.sub(r"^\d+: (?=\{)", "", m[3])))
    return out


def known_of(texts):
    """[(from ms, to ms, what it says)] of the rows before the last message: each stretch lasts until the next one's minute is over"""
    blocks = []
    for text in texts:
        for line in text.split("\n"):
            if m := BLOCK.match(line):
                at = datetime.datetime.strptime(f"{m[1]}:{m[2]} {m[3]} {m[4]} {m[5]}", "%H:%M %d %B %Y").replace(tzinfo=ZONE).timestamp() * 1000
                blocks.append((at, []))
            elif line.startswith("  - ") and blocks:
                blocks[-1][1].append(line[4:])
    ends = [at for at, _ in blocks[1:]] + [float("inf")]
    return [(at - 90_000, end + 90_000, line) for (at, lines), end in zip(blocks, ends) for line in lines]


def fits(item, row):
    kind, _, must = item[:3]
    row = re.sub(r"^(?:(?:the day before|\d+ days before), )?\d\d:\d\d(:\d\d)?: ", "", row)  # a row of the day so far may carry its own minute
    if kind == KINDS[5]:
        name, ref = must
        m = re.match(r"(\w+)(?: \(([^)]*)\))?", row)
        return bool(m) and m[1] == name and (not ref or not m[2] or m[2] == ref)
    if kind in KINDS[3:5]:
        name, words = must
        if kind == KINDS[3] and f'"line":"{name}"' in row:
            return True
        said = re.match(r'[^":{]+: "(.*?)"?$', row) or re.search(r'"words":"(.*?)"[,}]', row)
        return bool(said) and bool(words) and (norm(said[1]) == words or len(words) > 40 and norm(said[1])[:40] == words[:40])
    return bool(must) and must in norm(row)


def lay(items, thoughts):
    """For each new thing: the thoughts that have it as new and as known, whole ones and unfinished ones"""
    where = [{"new": [], "known": [], "unfinished": []} for _ in items]
    dropped = 0
    ids = {item[2][0]: i for i, item in enumerate(items) if item[0] == KINDS[3]}
    times, most = [item[1] for item in items], 60_000 + max([0] + [max(item[3], item[4]) for item in items])
    had = set()
    for n, (asked, whole, texts, _) in enumerate(thoughts):
        if not texts:
            continue
        dropped += sum(int(x) for x in LEFT_OUT.findall(texts[-1])) if whole else 0
        due = bisect.bisect_right(times, asked + 500)
        for rows_, how in ((news_of(texts[-1], asked), "new"), (known_of(texts[:-1]), "known")):
            taken = set()
            for early, late, row in rows_:
                named = re.search(r'"line":"([^"]+)"', row)
                near = range(bisect.bisect_left(times, early - most), min(due, bisect.bisect_right(times, late + most)))
                able = [i for i in near if i not in taken and not (named and items[i][0] == KINDS[3]) and early - items[i][4] <= items[i][1] <= late + items[i][3] and fits(items[i], row)]
                if named and ids.get(named[1], due) < due:
                    taken.add(ids[named[1]])
                    where[ids[named[1]]][how if whole else "unfinished"].append(n)
                if able:
                    best = min(able, key=lambda i: (i in had, max(early - items[i][1], items[i][1] - late, 0), late - items[i][1] if how == "new" else 0))
                    taken.add(best)
                    where[best][how if whole else "unfinished"].append(n)
                    if whole:
                        had.add(best)
    return where, dropped


def count(looks, lines_and_events, thoughts, since, until):
    items = []      # kind, when, what it must say, how much earlier its row may stand, how much later
    for asked, came, text, picture in looks:
        if since <= came < until and (found := parts_of(text)):
            # A look's row carries the time of its picture or of its answer: both are allowed.
            items.append((found[0], came, found[1], 3_000 + came - asked + 5_000, 3_000, picture))
    apart, lines = collections.Counter(), {}
    for topic, at, body in lines_and_events:
        if not since <= at < until:
            continue
        if topic == "world/events":
            if body.get("kind") in APART:
                apart[body["kind"]] += 1
            else:
                items.append((KINDS[5], at, (body.get("kind"), body.get("ref")), 300, 300))
        elif body.get("final") and body.get("words"):
            name, words = body["line"], norm(body["words"])
            told = lines.setdefault(name, [])
            if words and words not in [items[i][2][1] for i in told]:
                if told and not any(items[told[-1]][1] < t[0] <= at for t in thoughts):
                    items[told[-1]] = (*items[told[-1]][:2], (name, words), *items[told[-1]][3:])
                else:
                    told.append(len(items))
                    items.append((KINDS[4] if told[:-1] else KINDS[3], at, (name, words), 5_000 + 30_000, 5_000))
    items.sort(key=lambda i: i[1])
    where, dropped = lay(items, thoughts)
    last = max((asked for asked, whole, *_ in thoughts if whole), default=0)
    out = []
    for item, there in zip(items, where):
        new, known = sorted(set(there["new"])), sorted(set(there["known"]))
        seen = [n for n, (asked, whole, _, pictures) in enumerate(thoughts) if whole and item[0] == KINDS[2] and any(0 <= p - item[5] <= 1_000_000 for p in pictures)]
        how = ("twice as new" if len(new) > 1 else "once as new" if new else "only as known" if known else "as a picture" if seen else "not due yet" if item[1] > last - 500 else "only in one unfinished" if there["unfinished"] else "not told" if item[0] == KINDS[2] else "missing")
        first = min(new + known + seen, default=None)
        out.append((item, how, None if first is None else thoughts[first][0] - item[1]))
    return out, apart, dropped


HOWS = ("once as new", "twice as new", "only as known", "as a picture", "only in one unfinished", "missing", "not told", "not due yet")


def show(found, apart, dropped, thoughts, since, until, out=print):
    here = [t for t in thoughts if since <= t[0] < until]
    out(f"{len(here)} thoughts, {sum(t[1] for t in here)} of them whole; {len(found)} new things\n")
    out("| the new thing | how many | " + " | ".join(HOWS) + " | the first thought with it, after: the middle, nine in ten, the longest |\n|---|---:|" + "---:|" * len(HOWS) + "---|")
    for kind in KINDS + ("**all**",):
        some = [f for f in found if kind in (f[0][0], "**all**")]
        if not some:
            out(f"| {kind} | 0 |" + " |" * (len(HOWS) + 1))
            continue
        n, late = collections.Counter(how for _, how, _ in some), sorted(max(0, d) / 1000 for _, _, d in some if d is not None)
        out(f"| {kind} | {len(some)} | " + " | ".join(str(n[how]) for how in HOWS) + " | " + (f"{late[len(late) // 2]:.0f} s, {late[len(late) * 9 // 10]:.0f} s, {late[-1]:.0f} s" if late else "") + " |")
    events = collections.defaultdict(collections.Counter)
    for item, how, _ in found:
        if item[0] == KINDS[5]:
            events[item[2][0]][how] += 1
    bad = {k: v for k, v in events.items() if v["missing"] or v["only in one unfinished"] or v["twice as new"]}
    if bad:
        out("\nevents that are missing, or told twice: " + " · ".join(f"{k} " + ", ".join(f"{v[h]} {h}" for h in HOWS if v[h]) for k, v in sorted(bad.items())))
    out("\nin no sum, by name: " + (" · ".join(f"{k} {v}" for k, v in apart.most_common()) or "none"))
    out(f'the thoughts\' own word for what they left out, "(… not told)": {dropped}')
    n = collections.Counter(how for _, how, _ in found)
    due = len(found) - n["not due yet"]
    stand = n["once as new"] + n["twice as new"] + n["only as known"] + n["as a picture"]
    lost = n["missing"] + n["only in one unfinished"]
    out(f"\n**Check 2, nothing new is missing: {stand} of {due} stand in a thought: {'NOTHING TO COUNT' if not due else f'MISSED, {lost} lost' if lost else 'HELD' if stand == due else 'OPEN'}**" + (f"; open: {n['not told']} first looks" if n["not told"] else ""))
    out(f"**Check 3, nothing is told twice as new: {n['twice as new']}: {'HELD' if due and not n['twice as new'] else 'MISSED' if due else 'NOTHING TO COUNT'}**")
    return stand, due, n


def test():
    assert fits((KINDS[5], 0, ("face_gone", "f2")), "10:03: face_gone (f2)") and not fits((KINDS[5], 0, ("face_gone", "f2")), "10:03: face_gone (f3)") and fits((KINDS[5], 0, ("face_gone", "f2")), "the day before, 23:00: face_gone (f2)") and fits((KINDS[5], 0, ("face_gone", "f2")), "2 days before, 10:00: face_gone (f2)")
    at = datetime.datetime(2026, 12, 31, 13, 30, tzinfo=ZONE).timestamp() * 1000
    s = lambda n: at + n * 1000
    ask = lambda i, n, news, known="", cause="clock": {"id": f"a-{i}", "by": "stream", "what": "asked", "at_ms": s(n), "facts": {"cause": cause, "pictures": [n * 1_000_000]}, "words": {"messages": [{"role": "system", "content": "x"}, {"content": {"part": f"p{i}"}}, {"content": news}]}, "_known": known}
    answer = lambda i, n, ended="whole", text="": {"id": i, "what": "answered", "at_ms": s(n), "facts": {"ended": ended}, "words": {"text": text}}
    look = lambda i, n, text: [{"id": f"a-{i}-look", "by": "stream", "what": "asked", "at_ms": s(n), "facts": {"pictures": [n * 1_000_000]}, "words": {}}, answer(f"a-{i}-look", n + 2, "whole", text)]
    line = lambda n, name, words: {"t": "hearing/line", "at": s(n), "b": {"line": name, "final": True, "words": words}}
    event = lambda n, kind, ref=None: {"t": "world/events", "at": s(n), "b": {"kind": kind, "ref": ref}}
    asks = [
        ask(1, 20, 'A new moment.\nEvents since the last moment:\n  (2 more, not told)\n  - 5 s ago: facing (f1)\nHeard since the last moment:\n  - 9 s ago: 3: {"line":"l-1","said_to":"x","words":"Good"}\nWhat has happened since, oldest first:\n  - 8 s ago, you looked where you had looked 1 min before, and this is different there now: "moved, a red cup by the lamp; he waves"\nYour light:\n  - 1 s ago: left'),
        ask(2, 30, 'Heard since the last moment:\n  - 19 s ago: {"line":"l-1","words":"Good"}\n  - 2 s ago: {"line":"l-2","words":"Well"}'),
        ask(3, 40, "Events since the last moment:\n  - 1 s ago: arrived"),
        ask(4, 50, "Events since the last moment:\n  - 15 s ago: facing (f7)\n  - 14 s ago: facing (f7)", 'Your time so far:\nAt 13:30 on Thursday 31 December 2026:\n  - said to somebody else: "Only later"\n  - face_gone (f2)\nAt 13:50 on Thursday 31 December 2026:\n  - hand_on'),
    ]
    day = [{"what": "part", "is": f"p{i}", "text": a.pop("_known")} for i, a in enumerate(asks, 1)] + asks
    day += [answer("a-1", 25), answer("a-2", 35), answer("a-3", 41, "failed"), answer("a-4", 55)]
    day += look(5, 10, "changed: yes\nthing: moved, a red cup by the lamp\nwho: no\ndoing: he waves\nseen: a desk") + look(6, 12, "changed: no\nthing: no\nseen: a desk") + look(7, 14, "changed: yes\nthing: no\nwho: came, a tall one\nseen: a desk") + look(8, 16, "seen: a window and a door") + look(9, 29.5, "seen: a lone chair")
    told = [line(10, "l-1", "Good"), line(27, "l-2", "Well"), line(33, "l-3", "Only later"), line(34, "l-4", "Never"), line(70, "l-5", "Good"), line(71, "l-6", ""), event(15, "facing", "f1"), event(39, "arrived"), event(36, "face_gone", "f2"), event(37, "hand_on"), event(38, "paused"), line(28, "l-1", "Good"), line(31, "l-2", "Well then"), line(31.5, "l-2", "Well now then"), event(35, "facing", "f7"), event(35.4, "facing", "f7")]
    with tempfile.TemporaryDirectory() as folder:
        with open(folder + "/day.1.jsonl", "w") as f:
            f.write("\n".join(map(json.dumps, day)) + '\n{"half')
        with gzip.open(folder + "/bus.jsonl.gz", "wt") as f:
            for i, r in enumerate(told):
                f.write(json.dumps(r if i % 2 else {"header": {"topic": r["t"], "at_unix_ms": r["at"]}, "payload_b64": base64.b64encode(json.dumps(r["b"]).encode()).decode()}) + "\n")
        looks, thoughts = record(folder)
        found, apart, dropped = count(looks, list(bus([folder + "/bus.jsonl.gz"], ("hearing/line", "world/events"))), thoughts, s(0), s(100))
        got = {(i[0], i[2][0] if isinstance(i[2], tuple) else i[2]): how for i, how, _ in found}
        want = {(KINDS[0], "a red cup by the lamp"): "once as new", (KINDS[0], "a tall one"): "missing", (KINDS[2], "a window and a door"): "not told", (KINDS[2], "a lone chair"): "as a picture",
                (KINDS[3], "l-1"): "twice as new", (KINDS[3], "l-2"): "once as new", (KINDS[3], "l-3"): "only as known", (KINDS[3], "l-4"): "missing", (KINDS[3], "l-5"): "not due yet", (KINDS[4], "l-2"): "missing",
                (KINDS[5], "facing"): "once as new", (KINDS[5], "arrived"): "only in one unfinished", (KINDS[5], "face_gone"): "only as known", (KINDS[5], "hand_on"): "missing"}
        assert got == want, {k: (got.get(k), want.get(k)) for k in {*got, *want} if got.get(k) != want.get(k)}
        assert dropped == 2 and apart == {"paused": 1}, (dropped, apart)
        said = []
        stand, due, _ = show(found, apart, dropped, thoughts, s(0), s(100), said.append)
        assert (stand, due) == (9, 15) and "MISSED" in said[-2] and "MISSED" in said[-1], (stand, due, said[-2:])
        assert not any(w in " ".join(said) for w in ("cup", "Good", "tall", "Never")), said
    print("test: green")


def main():
    if sys.argv[1:] == ["--test"]:
        return test()
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("record"), p.add_argument("--day", required=True), p.add_argument("--from", dest="a", required=True), p.add_argument("--to", dest="b", required=True), p.add_argument("--bus", nargs="+", required=True), p.add_argument("--each")
    o = p.parse_args()
    since, until = (datetime.datetime.strptime(f"{o.day} {x}", "%Y-%m-%d %H:%M").replace(tzinfo=ZONE).timestamp() * 1000 for x in (o.a, o.b))
    looks, thoughts = record(o.record)
    thoughts = [t for t in thoughts if t[0] >= since]
    told = list(bus(o.bus, ("hearing/line", "world/events")))
    if missing := {"hearing/line", "world/events"} - {t for t, at, _ in told if since <= at < until}:
        sys.exit("NOT COUNTED: not in this recording: " + ", ".join(sorted(missing)))
    if not thoughts:
        sys.exit("NOT COUNTED: no thought in that time")
    found, apart, dropped = count(looks, told, thoughts, since, until)
    show(found, apart, dropped, thoughts, since, until)
    if o.each:
        with open(o.each, "w") as f:
            for item, how, _ in found:
                if how in ("missing", "not told", "only in one unfinished", "twice as new"):
                    f.write(f"{datetime.datetime.fromtimestamp(item[1] / 1000, ZONE):%H:%M:%S}\t{how}\t{item[0]}\t{item[2]}\n")


if __name__ == "__main__":
    main()
