"""What reached the judge of every part played, and was the first answer whole? Beside score.py, whose table it doesn't touch. No words, codes only.

    per_part.py RUN_FOLDER

score.py asks of a case to be let go that the last part was read and settled, and that the lamp took none of them. So a lamp that never heard the person, only
the assistant they talk with, looks as good as one that let the person go (Rooms A, 29 Dec). And of a second line it doesn't say whether the answer before it
was cut off (Rooms 16, 29 Dec). A part's line is the longest over it. "one line for several": two parts share it, so whether both speakers' words were in it is
to be looked at by hand. At the end both prints are joined case by case: right by score.py, and of those how many had every part let go in a line of its own.
"""
import collections, gzip, json, os, subprocess, sys

FIRST_ASKED = ("goes on", "answers it", "turns to a person", "a call comes in", "somebody comes in")


def rows(folder, name):
    path = os.path.join(folder, name)
    with (open(path) if os.path.exists(path) else gzip.open(path + ".gz", "rt")) as file:
        for one in file:
            try:
                yield json.loads(one)
            except ValueError:
                pass


lines, settled, replies, clock = {}, {}, collections.defaultdict(list), None
for one in rows(sys.argv[1], "bus.jsonl"):
    topic, at, body = one["t"], one["at"], one.get("b") or {}
    if topic == "hearing/line":
        gap = at - body["start_us"] / 1000
        clock = gap if clock is None else min(clock, gap)
        line = lines.setdefault(body["line"], {"start": body["start_us"] / 1000, "words": False, "for": None})
        line["end"], line["words"], line["for"] = at, line["words"] or bool(body.get("words")), (body.get("sound") or {}).get("for_ms") or line["for"]
    elif topic == "call/verdict" and body.get("settled"):
        settled[body["line"]] = body["called"]["open"]
    elif topic == "voice/line" and body.get("source") == "reply":
        replies[body.get("answers")].append((at, bool(body.get("cut"))))

scored = subprocess.run([sys.executable, "-I", os.path.join(os.path.dirname(os.path.abspath(__file__)), "score.py"), sys.argv[1]], stdout=subprocess.PIPE, text=True, check=True)
right = {row[6:].split(" | ")[0] for row in scored.stdout.splitlines() if row.startswith("case: ") and row.split(" | ")[1] == "right"}
parts, whole, first = collections.Counter(), collections.defaultdict(collections.Counter), collections.defaultdict(collections.Counter)
for case in rows(sys.argv[1], "cases.jsonl"):
    seen, names, firsts = [], [], []
    for part in case["said"]:
        spans = {}
        for name, line in lines.items():
            start = line["start"] + clock
            end = start + line["for"] if line["for"] else line["end"]
            if start < part["to"] - 200 and end > part["from"] + 200:
                spans[name] = end - start
        name = max(spans, key=spans.get, default=None)
        firsts = list(spans) if part is case["said"][0] else firsts
        names.append(name)
        seen.append("no line" if name is None else "no words" if not lines[name]["words"] else "not settled" if name not in settled else "for the lamp" if settled[name] else "let go")
        parts[seen[-1]] += 1
    more = "one line for several" if len(set(filter(None, names))) < len(list(filter(None, names))) else ""
    if case.get("want") == "let go" and case["kind"] not in FIRST_ASKED:
        whole[case["kind"]][("right" if case["id"] in right else "not right") + (", each part let go" if set(seen) == {"let go"} else ", not each part") + (", " + more if more else "")] += 1
    if case["kind"] in FIRST_ASKED:
        # A question the ear took for two lines is answered at either of them.
        told = [cut for name in firsts for at, cut in replies.get(name, []) if at < case["said"][1]["from"]]
        answer = "no first answer" if not told else "first answer whole" if not all(told) else "first answer cut"
        first[case["kind"]][("right, " if case["id"] in right else "not right, ") + answer + (", " + more if more else "")] += 1
        more = ", ".join(filter(None, [answer, more]))
    print("part: %s | %s%s" % (case["id"], " · ".join(seen), " | " + more if more else ""))
print("parts:", dict(parts))
for kind, counts in [*whole.items(), *first.items()]:
    print("%s: %s" % (kind, "; ".join("%s: %d" % one for one in counts.items())))
