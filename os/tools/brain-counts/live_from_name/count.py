#!/usr/bin/env python3
"""What would it cost to have the better reader hear a line live from the moment the lamp's name is heard, out of a talk?

    python3 -B -I count.py [--journal FILE]... [--from HH:MM] [--to HH:MM] RUN...
    python3 -B -I count.py --test

RUN: a folder with bus.jsonl(.gz), a line {"t": topic, "at": unix ms, "b": body}, or a file of `pai-bus record`. FILE: `journalctl -o
short-unix` of `pai-hear` for the same time. It prints counts and seconds: no word anybody said, no name, no place.

Counted: lines in which a sound like the name was heard (any score), with no talk open as they began and the lamp not asleep. A sleeping
lamp's lines are left out and told apart: they go to no other service until one was for the lamp.
  by sound     seconds of those lines' own sound (`sound.for_ms`): the least a live stream would be sent
  to the end   seconds from a line's start to its first final word of it: the most
  today        seconds in all requests to read a whole line (the journal's "a whole line of X s"), of all lines in the same time: more
               than these lines' own, as a line read again for another reason is in it too."""
import argparse, base64, bisect, datetime, gzip, json, os, re, sys, tempfile

ZONE = datetime.timezone(datetime.timedelta(hours=7))
WANTED = ("name/heard", "hearing/line", "call/verdict", "act/progress", "world/state", "gate/senses")
BEFORE_MS = 1_500  # NameHeard::BEFORE_US
WHOLE = re.compile(r"^(\d+\.\d+) .*pai-hear: a whole line of (\d+\.\d+) s")


def opened(name):
    return gzip.open(name, "rt", errors="replace") if name.endswith(".gz") else open(name, errors="replace")


def rows(name):
    if os.path.isdir(name):
        name = next(path for path in (os.path.join(name, one) for one in ("bus.jsonl", "bus.jsonl.gz", "rec.jsonl")) if os.path.exists(path))
    with opened(name) as file:
        for text in file:
            if not any(topic in text[:600] for topic in WANTED):
                continue
            try:
                one = json.loads(text)
                if "header" in one:
                    topic, at = one["header"]["topic"], one["header"]["at_unix_ms"]
                    body = json.loads(base64.b64decode(one["payload_b64"])) if topic in WANTED else None
                else:
                    topic, at, body = one["t"], one["at"], one["b"]
                if topic in WANTED and isinstance(body, dict):
                    yield at, topic, body
            except (ValueError, KeyError, TypeError):
                continue


def lay_out(told):
    """Each line that is over: when it began (wall, ms), its sound and its time to the final word in s, and what stood as it began."""
    told = sorted(told, key=lambda one: one[0])
    # The programs' own clock against the wall's, by what is stamped as it is sent.
    clocks = [(at, at * 1000 - body["at_us"]) for at, topic, body in told if topic in ("call/verdict", "act/progress") and body.get("at_us") is not None]
    times = [at for at, _ in clocks]
    if not clocks:
        sys.exit("no call/verdict and no act/progress in the record: its clock can't be read")

    def wall(us, near):
        here = bisect.bisect(times, near)
        some = sorted(clock for _, clock in clocks[max(0, here - 10):here + 10])
        return (us + some[len(some) // 2]) / 1000

    heard = sorted((at - (body.get("ago_ms") or 0), body.get("score") or 0) for at, topic, body in told if topic == "name/heard")
    said = [at for at, _ in heard]
    talk = [(at, bool(body.get("conversation_open"))) for at, topic, body in told if topic == "world/state"]
    # A sleeping lamp: its senses shut, its name alone listened for, or open for a sound like it.
    sleep = [(at, bool(body.get("name")) or body.get("why") == "like_its_name") for at, topic, body in told if topic == "gate/senses"]

    def stood(states, at):
        here = bisect.bisect(states, (at, True))
        return states[here - 1][1] if here else False

    lines = {}
    for at, topic, body in told:
        sound = body.get("sound")
        if topic != "hearing/line" or not body.get("final") or not sound or body.get("opened") == "typed" or body.get("start_us") is None:
            continue
        if body["line"] in lines:
            continue
        start, length = wall(body["start_us"], at), sound["for_ms"]
        its = [score for _, score in heard[bisect.bisect_left(said, start - BEFORE_MS):bisect.bisect_right(said, start + length)]]
        lines[body["line"]] = {"at": start, "sound": length / 1000, "end": max(at - start, length) / 1000,
                               "score": max(its, default=None), "talk": stood(talk, start), "asleep": stood(sleep, start)}
    return list(lines.values())


def clock(at):
    return datetime.datetime.fromtimestamp(at / 1000, ZONE).strftime("%H:%M")


def middle(values, of):
    values = sorted(values)
    return values[min(int(len(values) * of), len(values) - 1)] if values else 0


def tell(lines, whole, hours):
    named = [line for line in lines if line["score"] is not None and not line["talk"]]
    asleep = [line for line in named if line["asleep"]]
    named = [line for line in named if not line["asleep"]]
    out = [f"lines {len(lines)}, over {hours:.2f} h; with a sound like the name and no talk open: {len(named)} awake, {len(asleep)} asleep (left out)"]
    for least, most, what in ((0.9, 2, "0.9 and more"), (0.6, 0.9, "0.6 to 0.9"), (-1, 0.6, "under 0.6")):
        some = [line for line in named if least <= round(line["score"], 3) < most]
        out.append(f"  {what:12} {len(some):5} lines, {sum(line['sound'] for line in some):8.0f} s by sound")
    for key, what in (("sound", "by sound"), ("end", "to the end")):
        values = [line[key] for line in named]
        out.append(f"{what:10} {sum(values):8.0f} s in all, {sum(values) / 60 / max(hours, 0.01):5.1f} min an hour; "
                   f"a line: middle {middle(values, 0.5):.1f}, nine in ten under {middle(values, 0.9):.1f}, longest {max(values, default=0):.1f}")
    if whole is None:
        out.append("today      not counted: no journal of pai-hear was given")
    else:
        out.append(f"today      {sum(whole):8.0f} s in {len(whole)} requests to read a whole line, {sum(whole) / 60 / max(hours, 0.01):5.1f} min an hour")
    return out


def count(runs, journals, begin, end):
    within = lambda at: (not begin or clock(at) >= begin) and (not end or clock(at) < end)
    lines, whole, hours = [], [] if journals else None, 0.0
    # Run by run: each has its own clock, and the hours between two runs are nobody's.
    for run in runs:
        some = [line for line in lay_out(list(rows(run))) if within(line["at"])]
        if not some:
            continue
        first, last = min(line["at"] for line in some), max(line["at"] + line["end"] * 1000 for line in some)
        lines += some
        hours += (last - first) / 3_600_000
        for name in journals:
            with opened(name) as file:
                for text in file:
                    if (found := WHOLE.search(text)) and first <= float(found[1]) * 1000 <= last + 5_000:
                        whole.append(float(found[2]))
    if not lines:
        sys.exit("no line of anybody's in that time")
    return tell(lines, whole, hours)


def test():
    base = 1_800_000_000_000

    def row(topic, at, **body):
        return json.dumps({"t": topic, "at": base + at, "b": body})

    def line(name, at, long):
        return row("hearing/line", at + long + 400, line=name, final=True, start_us=at * 1000, sound={"for_ms": long})

    record = [row("call/verdict", 0, at_us=0),
              row("name/heard", 1_500, ago_ms=500, score=0.95), line("named", 800, 3_000),
              line("unnamed", 10_000, 2_000),
              row("world/state", 19_000, conversation_open=True), row("name/heard", 21_000, ago_ms=0, score=0.7), line("talk", 20_000, 2_000),
              row("world/state", 29_000, conversation_open=False), row("gate/senses", 29_500, open=False, why="asleep", name=True),
              row("name/heard", 31_000, ago_ms=0, score=0.7), line("sleeping", 30_000, 2_000)]
    with tempfile.TemporaryDirectory() as folder:
        for name, text in (("bus.jsonl", record), ("hear", [f"{base / 1000 + 4:.6f} lamp pai-hear: a whole line of 3.0 s: connected 1 ms"])):
            with open(os.path.join(folder, name), "w") as file:
                file.write("\n".join(text) + "\n")
        out = "\n".join(count([folder], [os.path.join(folder, "hear")], None, None))
    assert "lines 4," in out and "1 awake, 1 asleep" in out, out
    assert re.search(r"by sound +3 s in all", out), out
    assert re.search(r"to the end +3 s in all", out), out
    assert re.search(r"today +3 s in 1 requests", out), out
    print("ok")


if __name__ == "__main__":
    arguments = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    arguments.add_argument("runs", nargs="*")
    arguments.add_argument("--journal", action="append", default=[])
    arguments.add_argument("--from", dest="begin")
    arguments.add_argument("--to", dest="end")
    arguments.add_argument("--test", action="store_true")
    given = arguments.parse_args()
    if given.test:
        test()
    else:
        print("\n".join(count(given.runs, given.journal, given.begin, given.end)))
