#!/usr/bin/env python3
"""Somebody calls the lamp by its name while others talk. The ear is sure, and no last reading has "Lamp". Does it stand in the short piece of sound with the name, read by itself? `pai-hear` reads that piece today, but not where somebody spoke right before it (#13331, 8255565795).

    python3 -B -I the_short_piece.py cut OUT calls=RUN ... people=FOLDER ... [--rows ROWS.jsonl]      the pieces, as WAV files, and OUT/plan.json; no model
    python3 -B -I the_short_piece.py cut OUT wav=FILE.wav@SIGN,BEST ...                               the same out of a recording: the name's first sign and where it was heard best, in seconds
    python3 -B -I the_short_piece.py judge READ.json ...                                              how many have the name written; no word printed
    python3 -B -I the_short_piece.py --test

In between read them with `hear/asleep/read.py OUT READ.json` (hear-m2's: Parakeet and Nova, as the lamp asks them). Sound and words stay on the Mac they are on.
calls=   a play's folder with cases.jsonl and lamp/; only hearings within a played call by name, from 0.3 s before it to 3.5 s behind its beginning
people=  a folder of topics, one a file, of a time in which nobody called
--rows   only the hearings of the lines in there (`sure_unwritten.py`'s rows: those whose last reading has no "Lamp")
The edges are the program's own (`reads_a_name` in ear.rs), taken at a hearing's last word, if that is 0.9 and more: from 1.5 s before its first sign, but not before the open line began, to 0.15 s behind where it was surest, and 0.3 s of nothing after it.
Written means a call by the program's own words (`has_name` and not `needs_judge`): "the lamp" in a sentence is none.
Bars, set on 31 December before any run (8255565795): of the lost calls at least three in seven have it, and of the places where nobody called at most one in 22, both by the room's own reader, Parakeet. Fewer than 7 calls or 22 places, or more than a tenth of them unread: NOT COUNTED."""
import base64, collections, gzip, json, os, re, sys, wave

SURE, BEFORE_US, ENDS_US, QUIET, RATE = .9, 1_500_000, 150_000, 4_800, 16_000
CALL = re.compile(r"\W*((hey|hi|hello)\W+)?lamp\b", re.I)


def path_of(folder, name):
    paths = (os.path.join(folder, name + end) for end in (".jsonl", ".jsonl.gz"))
    return next((path for path in paths if os.path.exists(path)), None) or sys.exit(f"{os.path.basename(folder)}: no {name} in it")


def lines_in(path):
    with (gzip.open if path.endswith(".gz") else open)(path, "rt", errors="replace") as file:
        yield from file


def messages(folder, topic):
    for row in lines_in(path_of(folder, topic.replace("/", "_"))):
        try:
            message = json.loads(row)
            yield message["header"], json.loads(base64.b64decode(message["payload_b64"]))
        except (ValueError, KeyError, TypeError):
            continue


def edges(first_us, best_us, line_us=0):
    """What `pai-hear` cuts out: (from, to)."""
    to = best_us + ENDS_US
    return min(max(first_us - BEFORE_US, line_us), to), to


def hearings(names, lines):
    """Each hearing that ended sure: its edges, when it was in wall time, and the line it fell into."""
    spans = {}
    for header, line in lines:
        span = spans.setdefault(line["line"], [line["start_us"], header["at_us"], False])
        if not span[2]:
            span[1:] = header["at_us"], bool(line.get("final"))
    for header, heard in names:
        if heard.get("rising") or heard["score"] < SURE:
            continue
        best = header["at_us"] - heard.get("ago_ms", 0) * 1_000
        first = min(heard.get("hearing") or best, best)
        within = [(since, name) for name, (since, until, _) in spans.items() if since - BEFORE_US <= best <= until]
        since, name = max(within, default=(0, None))
        since_us, to_us = edges(first, best, since)
        yield {"hearing": heard.get("hearing"), "line": name, "from_us": since_us, "to_us": to_us, "at_ms": header["at_unix_ms"] - (header["at_us"] - best) / 1_000}


def sound(folder, wanted):
    """The samples of each (from, to), one way through the file. A block is stamped as its last sample is there."""
    stamp, blocks = re.compile(r'"at_us":\s*(\d+)'), [[] for _ in wanted]
    for row in lines_in(path_of(folder, "mic2_audio")):
        at = stamp.search(row, 0, 900)
        its = [n for n, (since, to) in enumerate(wanted) if at and since < int(at[1]) <= to + 20_000]
        if its and "payload_b64" in row:
            samples = base64.b64decode(json.loads(row)["payload_b64"]).split(b"\n", 1)[1]
            for n in its:
                blocks[n].append((int(at[1]), samples))
    for (since, to), its in zip(wanted, blocks):
        its.sort()
        if not its:
            yield b""
            continue
        whole = b"".join(samples for _, samples in its)
        begins = its[0][0] - len(its[0][1]) * 1_000_000 // (2 * RATE)
        at = lambda us: max(0, (us - begins) * RATE // 1_000_000) * 2
        yield whole[at(since):at(to)]


def write(out, name, samples):
    with wave.open(os.path.join(out, name), "wb") as file:
        file.setparams((1, 2, RATE, 0, "NONE", None))
        file.writeframes(samples + bytes(2 * QUIET))


def cut(out, args):
    os.makedirs(out, exist_ok=True)
    rows, plan, short = None, [], 0
    if "--rows" in args:
        at = args.index("--rows")
        rows = {json.loads(row)["line"] for row in lines_in(args[at + 1]) if row.strip()}
        args = args[:at] + args[at + 2:]
    for number, (kind, where) in enumerate(arg.split("=", 1) for arg in args):
        if kind == "wav":
            path, times = where.rsplit("@", 1)
            sign, best = (round(float(time) * 1_000_000) for time in times.split(","))
            since, to = edges(sign, best)
            with wave.open(path) as file:
                if (file.getframerate(), file.getnchannels(), file.getsampwidth()) != (RATE, 1, 2):
                    sys.exit(f"{os.path.basename(path)}: 16 kHz, one channel, 16 bits, please")
                file.setpos(min(file.getnframes(), since * RATE // 1_000_000))
                found = [({"hearing": best, "line": None, "from_us": since, "to_us": to}, file.readframes((to - since) * RATE // 1_000_000))]
        elif kind in ("calls", "people"):
            folder = os.path.join(where, "lamp") if kind == "calls" else where
            some = [one for one in hearings(messages(folder, "name/heard"), messages(folder, "hearing/line")) if rows is None or one["line"] in rows]
            if kind == "calls":
                said = [(case["id"], one["from"]) for case in map(json.loads, filter(str.strip, lines_in(path_of(where, "cases")))) for one in case.get("said") or [] if one.get("from") and CALL.match(one["words"])]
                for one in some:
                    one["call"] = next((name for name, since in said if since - 300 <= one["at_ms"] <= since + 3_500), None)
                some = [one for one in some if one["call"] is not None]
            found = zip(some, sound(folder, [(one["from_us"], one["to_us"]) for one in some]))
        else:
            sys.exit(__doc__)
        for one, samples in found:
            if len(samples) / 2 / RATE < (one["to_us"] - one["from_us"]) / 1_000_000 * .95:
                short += 1
                continue
            name = f"{number}-{one['hearing']}.wav"
            write(out, name, samples)
            # `piece`, `session` and `voice` are what read.py asks for.
            plan.append({**one, "file": name, "piece": "half", "kind": "calls" if kind == "calls" else "people", "session": str(number), "voice": kind, "s": round(len(samples) / 2 / RATE, 2)})
    with open(os.path.join(out, "plan.json"), "w") as file:
        json.dump(plan, file)
    print(f"{len(plan)} pieces, {dict(collections.Counter(one['kind'] for one in plan))}; {short} left out, as their sound isn't whole")


def a_call(text):
    """`has_name(text) && !needs_judge(text)`, as in pai_msgs::address."""
    greeting, opening, rest = False, True, text or ""
    while match := re.search(r"[^\W_]+", rest):
        word, rest = match[0].lower(), rest[match.end():]
        if word == "lamp" and (greeting or opening and re.match(r"\s*($|[,.!?，。！？])", rest)):
            return True
        greeting, opening = word in ("hey", "hi", "hello"), opening and word in ("um", "uh", "oh", "ah", "okay", "ok")
    return False


def judge(reads, out=print):
    table = collections.defaultdict(lambda: [0, 0, 0, set()])
    for one in reads:
        its = table[one["who"], one["kind"]]
        if "got" not in one or not one.get("ended", True):
            its[2] += 1
            continue
        its[0] += 1
        if a_call(one["got"]):
            its[1] += 1
            its[3].add(str(one.get("call") or one["hearing"]))
    out("| read by | what | read | the name written, as a call | not read |\n|---|---|---:|---:|---:|")
    for (who, kind), (read, has, bad, _) in sorted(table.items()):
        out(f"| {who} | {'lost calls' if kind == 'calls' else 'nobody called'} | {read} | {has} | {bad} |")
    (calls, won, lost, which), (people, wrong, missing, whose) = table["parakeet", "calls"], table["parakeet", "people"]
    out(f"\nBy Parakeet, calls: {', '.join(sorted(which)) or 'none'}; nobody called: {', '.join(sorted(whose)) or 'none'}")
    if calls < 7 or people < 22 or lost * 10 > calls + lost or missing * 10 > people + missing:
        return out("**NOT COUNTED:** too few, or too many weren't read")
    out(f"**{'HELD' if won * 7 >= 3 * calls and wrong * 22 <= people else 'MISSED'}:** {won} of {calls} lost calls, three in seven wanted; {wrong} of {people} where nobody called, one in 22 allowed")


def test():
    import tempfile
    assert edges(10_000_000, 10_400_000) == (8_500_000, 10_550_000)
    assert edges(10_000_000, 10_400_000, 9_000_000) == (9_000_000, 10_550_000), "not before the line"
    for text, call in (("Hey Lamp", True), ("so I said hey, lamp what", True), ("Lamp.", True), ("Um, Lamp, off", True), ("turn the lamp on", False), ("Look at the lamplight", False), ("a man", False), ("", False), ("well Lamp.", False)):
        assert a_call(text) == call, text
    with tempfile.TemporaryDirectory() as root:
        run, lamp = os.path.join(root, "run"), os.path.join(root, "run", "lamp")
        os.makedirs(lamp)
        S, header = 1_000_000, lambda at: {"at_us": at, "at_unix_ms": 5_000_000 + at / 1_000}
        def put(topic, rows):
            with gzip.open(os.path.join(lamp, topic + ".jsonl.gz"), "wt") as file:
                file.writelines(json.dumps({"header": header(at), "payload_b64": base64.b64encode(body).decode()}) + "\n" for at, body in rows)
        said = lambda **body: json.dumps(body).encode()
        # Each sample is the number of its block, so that the edges can be read off.
        put("mic2_audio", [(at * 20_000, said(n=at) + b"\n" + at.to_bytes(2, "little") * 320) for at in range(1, 1_000) if not 745 <= at < 760])
        put("hearing_line", [(4 * S, said(line="a", start_us=3 * S, final=False)), (9 * S, said(line="a", start_us=3 * S, final=True)), (30 * S, said(line="a", start_us=3 * S, final=True)), (12 * S, said(line="b", start_us=11 * S, final=False)), (19 * S, said(line="b", start_us=11 * S, final=True))])
        put("name_heard", [(6 * S, said(hearing=6 * S, score=.6, ago_ms=0, rising=True)), (6_500_000, said(hearing=6 * S, score=.97, ago_ms=100)), (12 * S, said(hearing=11_600_000, score=.95, ago_ms=0)), (15_500_000, said(hearing=15_500_000, score=.95, ago_ms=0)), (17 * S, said(hearing=17 * S, score=0, ago_ms=0))])
        with open(os.path.join(run, "cases.jsonl"), "w") as file:
            file.writelines(json.dumps({"id": name, "said": [{"from": 5_000_000 + at, "to": 5_000_000 + at + 2_000, "words": words}]}) + "\n" for name, at, words in (("c1", 5_500, "Hey Lamp, what time is it?"), ("c2", 11_400, "Lamp, stop"), ("c3", 15_300, "They have a lamp")))
        out = os.path.join(root, "out")
        cut(out, ["calls=" + run])
        plan = {one["call"]: one for one in json.load(open(os.path.join(out, "plan.json")))}
        assert {name: (one["line"], one["from_us"], one["to_us"]) for name, one in plan.items()} == {"c1": ("a", 4_500_000, 6_550_000), "c2": ("b", 11 * S, 12_150_000)}, plan
        with wave.open(os.path.join(out, plan["c1"]["file"])) as file:
            samples = memoryview(file.readframes(file.getnframes())).cast("h")
        assert len(samples) == 2_050 * 16 + QUIET and samples[0] == 226 and samples[2_050 * 16 - 1] == 328 and samples[-1] == 0, (len(samples), samples[0], samples[2_050 * 16 - 1])
        cut(out, ["people=" + lamp])
        # The third fell into the hole in the sound.
        assert [one["hearing"] for one in json.load(open(os.path.join(out, "plan.json")))] == [6 * S, 11_600_000]
        with open(os.path.join(root, "rows"), "w") as file:
            file.write('{"line": "b"}\n')
        cut(out, ["people=" + lamp, "--rows", os.path.join(root, "rows")])
        assert [one["line"] for one in json.load(open(os.path.join(out, "plan.json")))] == ["b"]
        write(out, "long.wav", bytes(2 * RATE * 9))
        cut(out, [f"wav={os.path.join(out, 'long.wav')}@4,4.5"])
        assert json.load(open(os.path.join(out, "plan.json")))[0]["s"] == 2.15
    read = lambda kind, n, words: {"who": "parakeet", "kind": kind, "hearing": n, "got": words, "ended": True}
    for won, wrong, wanted in ((3, 1, "**HELD"), (2, 1, "**MISSED"), (3, 2, "**MISSED")):
        reads, told = [read("calls", n, "Hey Lamp" if n < won else "Hey man") for n in range(7)] + [read("people", n, "hi lamp" if n < wrong else "the lamp") for n in range(22)], []
        judge(reads, told.append)
        assert told[-1].startswith(wanted), told
        judge(reads[1:], told.append)
        assert told[-1].startswith("**NOT COUNTED") and not any("Hey" in one or "hi lamp" in one for one in told), told
    print("all as it should be")


def main():
    args = sys.argv[1:]
    if args == ["--test"]:
        return test()
    if len(args) > 2 and args[0] == "cut":
        return cut(args[1], args[2:])
    if len(args) > 1 and args[0] == "judge":
        return judge([one for path in args[1:] for one in json.load(open(path))])
    sys.exit(__doc__)


if __name__ == "__main__":
    main()
