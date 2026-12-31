#!/usr/bin/env python3
"""What makes a slow answer slow? From the end of somebody's words to the lamp's first sound, cut into its parts.

    python3 -B -I slow.py [--journal FILE]... [--split HH:MM]... [--from HH:MM] [--to HH:MM] RUN...

RUN: a folder with bus.jsonl(.gz), a line {"t": topic, "at": unix ms, "b": body}, or a file of `pai-bus record`. FILE: `journalctl -o short-unix`
of `pai-mind` and `pai-speak` for the same time (or `short-iso-precise`, or the ordinary one, whose whole seconds are up to 1 s early); without it the parts marked * stay together. `--split`: when a new
build came on the lamp; each stretch is told by itself. It prints counts, times and line ids: no word anybody said, no name, no place.

The parts, each from the end of the one before:
  settled   the last sound of their speech -> the line is over and first read (`hearing/line`, final)
  reread    -> its better reading, where one came before the verdict
  whom      -> it is known for good that it was for the lamp (`call/verdict`, settled)
  memory*   -> the model is asked: the world, memory, settings and functions are read (pai-mind: "asked at")
  model*    -> its first word or act ("begun at")
  acts*     -> the first words to say, and those given to the voice: long where it acted first and was asked again
  waits*    in the voice, all that isn't the next: its turn, somebody who speaks, the first third of a second kept in hand
  maker*    the voice's service, from the request to its first sound
and the loudspeaker is in `waits`: its first sound is told as it is heard."""
import argparse, bisect, base64, collections, datetime, gzip, json, lzma, os, re, sys, math

ZONE = datetime.timezone(datetime.timedelta(hours=7))
WANTED = ("hearing/line", "hearing/turn", "call/verdict", "mind/decision", "act/progress")
PARTS = ("settled", "reread", "whom", "memory", "model", "acts", "waits", "maker")
SLOW_MS, LATE_MS = 4_000, 900
MIND = re.compile(r"pai-mind: line (\S+): [a-z_ ]+; first words (?:(\d+) ms|none), the end (\d+) ms after it came; \d+ acts(?:; model 1: asked at (\d+) ms, (?:begun at (\d+) ms|not begun))?")
VOICE = re.compile(r"pai-speak: \d+ letters from \w+.*?: connected (?:(\d+) ms|never), answered (?:(\d+) ms|never), first sound (?:(\d+) ms|never), .*; (\d+) ms in all")


def opened(name):
    """A record or a journal as text, packed or not: by its first bytes, not by its name. The lamp packs its closed ones with xz (31 Dec, #13270), and read as plain text such a file holds no line at all."""
    with open(name, "rb") as file:
        head = file.read(6)
    how = gzip.open if head[:2] == b"\x1f\x8b" else lzma.open if head == b"\xfd7zXZ\x00" else open
    return how(name, "rt", errors="replace")


def rows(name):
    if os.path.isdir(name):
        name = next(path for path in (os.path.join(name, one) for one in ("bus.jsonl", "bus.jsonl.gz", "bus.jsonl.xz", "rec.jsonl")) if os.path.exists(path))
    with opened(name) as file:
        some = False
        for text in file:
            if not any(topic in text[:600] for topic in WANTED):
                continue
            try:
                one = json.loads(text)
                if "header" in one:
                    topic, at, body = one["header"]["topic"], one["header"]["at_unix_ms"], one["payload_b64"]
                    body = json.loads(base64.b64decode(body)) if topic in WANTED else None
                else:
                    topic, at, body = one["t"], one["at"], one["b"]
                if topic in WANTED and isinstance(body, dict):
                    some = True
                    yield at, topic, body
            except (ValueError, KeyError, TypeError):
                continue
    if not some:
        # A nought out of a file that nobody could read looks like a good one.
        sys.exit(f"{name}: not one row of {', '.join(WANTED)} in it")


def when(text, near):
    """When a line of a journal was written, in unix ms: `short-unix`, an ISO date, or the ordinary "Dec 31 06:19:03", which has no year and is told by the one that lies nearest to `near`. None where it has none of them."""
    head = text.split(" ", 1)[0]
    try:
        return float(head) * 1000 if re.fullmatch(r"\d+\.\d+", head) else datetime.datetime.fromisoformat(re.sub(r"([+-]\d\d)(\d\d)$", r"\1:\2", head)).timestamp() * 1000
    except ValueError:
        pass
    found = re.match(r"([A-Z][a-z]{2}) +(\d+) (\d\d:\d\d:\d\d(?:\.\d+)?) ", text)
    if not found or near is None:
        return None
    year = datetime.datetime.fromtimestamp(near / 1000, ZONE).year
    kind = "%Y %b %d %H:%M:%S" + (".%f" if "." in found[3] else "")
    some = []
    for one in (year - 1, year, year + 1):
        try:
            some.append(datetime.datetime.strptime(f"{one} {found[1]} {found[2]} {found[3]}", kind).replace(tzinfo=ZONE).timestamp() * 1000)
        except ValueError:
            continue
    return min(some, key=lambda at: abs(at - near), default=None)


def missing(told, topics):
    """What a record has not one row of, told aloud: without `call/pause` "another voice in the line" was 0 where it was 3 (tests-9674 on #13270, 31 Dec)."""
    gone = [topic for topic in topics if topic not in {topic for _, topic, _ in told}]
    return [f"**NOT IN THIS RECORD: {', '.join(gone)}.** Whatever is read from it stands as 0 below and isn't counted.", ""] if gone else []


def journal(names, near=None):
    """What the mind told of each line, by its id, and each request of the voice: (when it began, ms to its first sound)."""
    mind, voice = {}, []
    for name in names:
        with opened(name) as file:
            for text in file:
                found = MIND.search(text)
                if found:
                    line, first, _, asked, begun = found.groups()
                    mind.setdefault(line, tuple(int(one) if one else None for one in (asked, begun, first)))
                    continue
                found = VOICE.search(text)
                if not found:
                    continue
                over = when(text, near)
                if over is None:
                    continue
                parts = [int(one) if one else None for one in found.groups()]
                if None not in parts[:3]:
                    voice.append((over - parts[3], sum(parts[:3])))
    return mind, sorted(set(voice))


def answers(told, mind, voice):
    """Each line for the lamp that was answered aloud: when it was said, its id, and its parts in ms."""
    told = sorted(told, key=lambda one: one[0])
    # The programs' own clock against the wall's, by what is stamped as it is sent.
    clocks = [(at, at * 1000 - body["at_us"]) for at, topic, body in told if topic in ("call/verdict", "act/progress") and body.get("at_us")]
    times = [at for at, _ in clocks]

    def wall(us, near):
        here = bisect.bisect(times, near)
        some = sorted(clock for _, clock in clocks[max(0, here - 10):here + 10])
        return (us + some[len(some) // 2]) / 1000

    lines, settled, decided, spoken, turns = {}, {}, {}, collections.defaultdict(list), []
    for at, topic, body in told:
        if topic == "hearing/line" and body.get("final"):
            line = lines.setdefault(body["line"], {"finals": [], "end": None, "verdict": None})
            line["finals"].append((at, body.get("again")))
            if line["end"] is None and body.get("sound") and body.get("opened", "person") != "typed" and clocks:
                line["end"] = wall(body["start_us"] + body["sound"]["for_ms"] * 1000, at)
        elif topic == "hearing/turn":
            turns.append((at, body["line"], body["state"], body.get("words")))
        elif topic == "call/verdict" and body.get("settled") and body.get("line"):
            # Called by its name it's settled at once, and the record may have that before the line itself (Brain Loop on #13122, 29 Dec).
            if body["called"]["open"]:
                settled.setdefault(body["line"], at)
        elif topic == "mind/decision" and body.get("cause") == "line":
            for name in [body["cause_id"], *body.get("also", [])]:
                decided.setdefault(body["id"], name)
        elif topic == "act/progress" and body.get("kind") == "speech" and body.get("status") == "started" and body.get("cause"):
            spoken[body["cause"]].append((wall(body["at_us"], at), body["took_ms"]))
    for name, line in lines.items():
        line["verdict"] = settled.get(name)
    first = {}
    for cause, starts in spoken.items():
        name = decided.get(cause, cause)
        if name in lines:
            first[name] = min(starts + ([first[name]] if name in first else []))
    began = [at for at, _ in voice]
    out = []
    for name, line in lines.items():
        if line["end"] is None or line["verdict"] is None or name not in first:
            continue
        sound, took = first[name]
        # In the order they lie in: one that was there before the one before it took nothing.
        marks = [line["end"], line["finals"][0][0], max([at for at, _ in line["finals"] if at <= line["verdict"]], default=line["finals"][0][0]), line["verdict"], sound - took, sound]
        for n in range(1, len(marks)):
            marks[n] = min(max(marks[n], marks[n - 1]), sound)
        settled, reread, whom, thinks, says = (b - a for a, b in zip(marks, marks[1:]))
        parts = {"settled": settled, "reread": reread, "whom": whom, "memory": 0, "model": 0, "acts": thinks, "waits": says, "maker": 0}
        if None not in mind.get(name, (None,) * 3):
            asked, begun, _ = mind[name]
            parts["memory"] = min(asked, thinks)
            parts["model"] = min(max(begun - asked, 0), thinks - parts["memory"])
            parts["acts"] = thinks - parts["memory"] - parts["model"]
        here = bisect.bisect_left(began, marks[4] - 300)
        if here < len(voice) and voice[here][0] <= sound:
            parts["maker"] = min(voice[here][1], says)
            parts["waits"] = says - parts["maker"]
        others = any(marks[4] - 100 <= at <= sound and other != name and state in ("speaking", "pausing", "resumed") for at, other, state, _ in turns)
        out.append({"at": line["end"], "line": name, "all": sound - line["end"], "others": others, "mind": name in mind, "voice": parts["maker"] > 0, **parts})
    return sorted(out, key=lambda one: one["at"])


def middle(values, of=0.5):
    """The middle; for nine in ten the shortest that nine in ten don't exceed: of ten it is the ninth (Customize on #13122, 29 Dec)."""
    values = sorted(values)
    at = int(len(values) * of) if of <= 0.5 else math.ceil(round(len(values) * of, 6)) - 1
    return values[max(min(at, len(values) - 1), 0)] if values else 0


def clock(at):
    return datetime.datetime.fromtimestamp(at / 1000, ZONE).strftime("%H:%M:%S")


def tell(name, some):
    if not some:
        return [f"## {name}: no answer"]
    slow = [one for one in some if one["all"] > SLOW_MS]
    usual = {part: middle([one[part] for one in some if one not in slow]) for part in PARTS}
    out = [f"## {name}: {len(some)} answers, the middle {middle([one['all'] for one in some]) / 1000:.1f} s, nine in ten {middle([one['all'] for one in some], 0.9) / 1000:.1f} s, over 4 s: {len(slow)}",
           f"(the mind's journal for {sum(one['mind'] for one in some)} of them, the voice's for {sum(one['voice'] for one in some)})", "",
           "| ms | " + " | ".join(PARTS) + " |", "|---|" + "---:|" * len(PARTS)]
    for what, which in (("the others, middle", [one for one in some if one not in slow]), ("the others, nine in ten", None), ("the slow ones, middle", slow)):
        which, of = ([one for one in some if one not in slow], 0.9) if which is None else (which, 0.5)
        out.append(f"| {what} | " + " | ".join(f"{middle([one[part] for one in which], of):.0f}" for part in PARTS) + " |")
    laid = collections.defaultdict(list)
    for one in slow:
        laid[max(PARTS, key=lambda part: one[part] - usual[part])].append(one)
    out += ["", "what made the slow ones slow: " + (", ".join(f"{part} {len(which)}" for part, which in sorted(laid.items(), key=lambda one: -len(one[1]))) or "none")]
    late = [one for one in some if one["voice"] and one["maker"] >= LATE_MS]
    out.append(f"the voice's service a second late: {len(late)} of {sum(one['voice'] for one in some)}, {sum(one in slow for one in late)} of them slow answers")
    for one in slow:
        worst = max(PARTS, key=lambda part: one[part] - usual[part])
        out.append(f"  {clock(one['at'])}  {one['all'] / 1000:.1f} s  {worst} +{(one[worst] - usual[worst]) / 1000:.1f} s" + ("  (somebody else spoke while it waited)" if one["others"] else "")
                   + "   " + " ".join(f"{part} {one[part]:.0f}" for part in PARTS if one[part] >= 1) + f"   {one['line'][-22:]}")
    return out


def main():
    asks = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    asks.add_argument("--journal", action="append", default=[])
    asks.add_argument("--split", action="append", default=[], help="HH:MM, or YYYY-MM-DDTHH:MM")
    asks.add_argument("--from", dest="begins", help="the same")
    asks.add_argument("--to", dest="ends", help="the same")
    asks.add_argument("runs", nargs="+")
    args = asks.parse_args()
    told = [row for run in args.runs for row in rows(run)]
    every = {one["line"]: one for one in answers(told, *journal(args.journal, told[-1][0] if told else None))}
    every = sorted(every.values(), key=lambda one: one["at"])
    if not every:
        had = collections.Counter(topic for _, topic, _ in told)
        finals = [body for _, topic, body in told if topic == "hearing/line" and body.get("final")]
        print(f"no line was answered aloud in it. Read: {dict(had)}; final lines {len(finals)}, with their length {sum(bool(one.get('sound')) for one in finals)}; "
              f"settled for the lamp {sum(topic == 'call/verdict' and bool(body.get('settled')) and body['called']['open'] for _, topic, body in told)}; "
              f"speech begun {sum(topic == 'act/progress' and body.get('kind') == 'speech' and body.get('status') == 'started' for _, topic, body in told)}")
        return

    def at(text):
        """A time of day alone is that of the last day in it."""
        day = datetime.datetime.fromtimestamp(every[-1]["at"] / 1000, ZONE)
        when = datetime.datetime.fromisoformat(text) if "T" in text else datetime.datetime.combine(day.date(), datetime.time.fromisoformat(text))
        return when.replace(tzinfo=ZONE).timestamp() * 1000

    begins, ends = at(args.begins) if args.begins else 0, at(args.ends) if args.ends else float("inf")
    every = [one for one in every if begins <= one["at"] < ends]
    marks = [begins, *sorted(at(one) for one in args.split), ends]
    for a, b in zip(marks, marks[1:]):
        some = [one for one in every if a <= one["at"] < b]
        name = f"{clock(some[0]['at'])} to {clock(some[-1]['at'])}" if some else (f"from {clock(a)}" if a else "before")
        print("\n".join(tell(name, some)) + "\n")


if __name__ == "__main__":
    main()
