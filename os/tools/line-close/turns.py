"""turns.py [--wrong HH:MM:SS,..] [--right HH:MM:SS,..] [--from HH:MM] [--to HH:MM] RUN... : two people who talk to each other take turns, one
begins as the other ends. Does that part the lines said to somebody else from those said to the lamp, where nobody said its name?

RUN: a folder with a list's bus.jsonl (.gz too), or the file itself. Counts and times only, no word that was said.
Of each line that is over, has words, and wasn't called by name, touch or typing: what sounded last before it, another line or the lamp
itself (`speaker/played`), how long before (0 where they overlap), and whether that line was in another voice (`sound.voice`, as last told).
`took`: the judge said it was for the lamp. `let go`: it said it wasn't. The clocks are Hanoi's, as the readers of the day gave them: lines they
found wrongly or rightly taken; each matches the line that began or ended within two seconds of it.
Bar, before any run: of the wrongly taken at least half begin within 1 s of somebody else's line, of the rightly taken at most 1 in 10."""
import argparse, collections, datetime, json, os, statistics, sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from closing import opened

ZONE = datetime.timezone(datetime.timedelta(hours=7))
TOPICS = ('"hearing/line"', '"call/verdict"', '"speaker/played"')
STEPS = ((0.3, "under 0.3 s"), (1, "0.3 to 1 s"), (3, "1 to 3 s"), (10, "3 to 10 s"), (float("inf"), "10 s and more"))
clock = lambda at_ms: datetime.datetime.fromtimestamp(at_ms / 1000, ZONE)
seconds = lambda text: sum(int(part) * unit for part, unit in zip(text.split(":"), (3600, 60, 1)))
of_day = lambda at_ms: (lambda at: at.hour * 3600 + at.minute * 60 + at.second)(clock(at_ms))


def read(path):
    lines, verdicts, voices, own = {}, {}, {}, []
    for text in opened(path):
        head = text[:90]
        if not any(topic in head for topic in TOPICS):
            continue
        event = json.loads(text)
        body = event.get("b") or {}
        if '"speaker/played"' in head:
            if body.get("to", 0) > body.get("from", 0):
                own.append((body["start_us"], body["end_us"]))
        elif '"call/verdict"' in head:
            if body.get("settled") and body.get("line"):
                verdicts[body["line"]] = body.get("called") or {}
        else:
            for known in body.get("voices") or []:
                voices[known["of"]] = known.get("voice")
            if body.get("final"):
                sound = body.get("sound") or {}
                if sound.get("voice") is not None:
                    voices[body["line"]] = sound["voice"]
                # Its end by the lamp's own clock: the beginning, and how long was spoken.
                lines[body["line"]] = {"id": body["line"], "from": body["start_us"], "to": body["start_us"] + sound.get("for_ms", 0) * 1000,
                                       "words": bool(body.get("words")), "at": event["at"]}
    said = sorted(lines.values(), key=lambda line: line["from"])
    for line in said:
        line["called"], line["voice"] = verdicts.get(line["id"], {}), voices.get(line["id"])
    return said, sorted(own)


def before(line, said, own):
    """What sounded last before `line`: whose, how long before in s, and whether in another voice."""
    others = [(one["to"], one) for one in said if one["words"] and one["from"] < line["from"]]
    lamp = max((end for start, end in own if start < line["from"]), default=None)
    end, other = max(others, key=lambda one: one[0], default=(None, None))
    if end is None and lamp is None:
        return None
    if end is None or lamp is not None and lamp > end:
        return "the lamp", max(0, line["from"] - lamp) / 1e6, None
    voice = None if None in (other["voice"], line["voice"]) else other["voice"] != line["voice"]
    return "a line", max(0, line["from"] - end) / 1e6, voice


def main():
    ask = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ask.add_argument("runs", nargs="+")
    for name in ("--wrong", "--right"):
        ask.add_argument(name, default="")
    ask.add_argument("--from", dest="since", default="00:00")
    ask.add_argument("--to", dest="until", default="24:00")
    args = ask.parse_args()
    marks = {name: [seconds(one) for one in getattr(args, name).split(",") if one] for name in ("wrong", "right")}
    groups, found = collections.defaultdict(list), collections.Counter()
    for run in args.runs:
        said, own = read(run if os.path.isfile(run) else run + "/bus.jsonl")
        # Each clock is of one line: the judged one that began or ended nearest to it.
        marked = {}
        for name, clocks in marks.items():
            for one in clocks:
                near = lambda line: min(abs(of_day(line["at"]) - (line["to"] - line["from"]) / 1e6 - one), abs(of_day(line["at"]) - one))
                line = min((line for line in said if line["words"] and line["called"]), key=near, default=None)
                if line and near(line) <= 2:
                    marked[line["id"]] = name
        # `at` is the computer's clock in ms, the lines' own times the lamp's: the last message of a line comes soon after its end.
        for line in said:
            at = of_day(line["at"])
            why = line["called"].get("why")
            if not line["words"] or not line["called"] or not seconds(args.since) <= at < seconds(args.until):
                continue
            mark = marked.get(line["id"])
            taken = line["called"].get("open")
            if taken and why != "for_me" and not mark:
                continue
            last = before(line, said, own)
            if last is None:
                continue
            groups["took" if taken else "let go"].append(last)
            if mark:
                groups[mark].append(last)
                found[mark] += 1
    if not groups:
        sys.exit("no judged line in there")
    print("| | lines | the lamp was last | " + " | ".join(f"a line, {name}" for _, name in STEPS) + " | within 1 s | of these in another voice · the same · not known |\n|---|---:|---:|" + "---:|" * (len(STEPS) + 1) + "---|")
    for name in ("wrong", "right", "took", "let go"):
        of = groups[name]
        if not of:
            continue
        lines = [one for one in of if one[0] == "a line"]
        steps = collections.Counter(next(step for most, step in STEPS if gap < most) for _, gap, _ in lines)
        near = [voice for _, gap, voice in lines if gap < 1]
        print(f"| {name} | {len(of)} | {len(of) - len(lines)} | " + " | ".join(str(steps[step]) for _, step in STEPS) + f" | {100 * len(near) / len(of):.0f}% | {near.count(True)} · {near.count(False)} · {near.count(None)} |")
    gaps = [gap for whose, gap, _ in groups["let go"] if whose == "a line"]
    if gaps:
        print(f"\nBefore a line that was let go the one before had ended {statistics.median(gaps):.1f} s ago in the middle.")
    print("Clocks given and found: " + ", ".join(f"{name} {found[name]} of {len(clocks)}" for name, clocks in marks.items()))


if __name__ == "__main__":
    main()
