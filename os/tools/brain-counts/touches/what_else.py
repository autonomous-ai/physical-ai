"""Touches on the head that nobody made: what else happened then, and never otherwise?
usage: python3 -B -I what_else.py RUN… [--before 1.5]
A run is a folder with bus.jsonl or bus.jsonl.gz, a line {"t": topic, "at": unix ms, "b": body}, or a file of `pai-bus record` (.gz too), of a
stretch with the lamp untouched. Give the quiet hours around the touches too: they say what is ordinary.

It prints topics, names of fields and numbers. No word that was said, no text, no id.
1. Each touch: when each pad was on, by `controls/touch_state`'s `active_mask`, and the lengths against a beat of 46.3 ms.
2. The moments: which field changed in the `--before` seconds before a touch began (and 0.1 s after) more often than it does by chance.
3. The minutes: which numbers lay differently from the first touch to the last than in all the rest."""
import base64, bisect, collections, gzip, json, math, os, sys, time

SKIP = ("audio", "over_voice", "jpeg", "image", "speaker/play\"", "raw")
TIMES = ("_us", "_ms", "_ns", "seq", "sequence", "stamp", "boot", "clock", "session", "revision", "generation", "epoch", "at", "n")
BEAT = 46.3


def rows(name):
    if os.path.isdir(name):
        name = next(p for p in (os.path.join(name, "bus.jsonl"), os.path.join(name, "bus.jsonl.gz")) if os.path.exists(p))
    with (gzip.open(name, "rt", errors="replace") if name.endswith(".gz") else open(name, errors="replace")) as lines:
        for line in lines:
            if len(line) > 60_000 or any(s in line[:120] for s in SKIP):
                continue
            try:
                one = json.loads(line)
                if "header" in one:
                    body = json.loads(base64.b64decode(one["payload_b64"]))
                    # `at_us` counts from the lamp's start, so by it alone hours would be made of minutes
                    yield one["header"]["topic"], one["header"]["at_unix_ms"] / 1000, body
                else:
                    yield one["t"], one["at"] / 1000, one["b"]
            except (ValueError, KeyError, TypeError):
                continue  # cut off as the recording ended, or not JSON


def leaves(body, name=""):
    if isinstance(body, dict):
        for key, value in body.items():
            if not any(key == t or t[0] == "_" and key.endswith(t) for t in TIMES):
                yield from leaves(value, f"{name}.{key}" if len(key) < 32 and key.replace("_", "").isalpha() else f"{name}.*")
    elif isinstance(body, list):
        yield name + "[]", len(body)
        for value in body[:8]:
            if isinstance(value, dict):
                mark = next((str(value[k]) for k in ("source", "name", "part") if isinstance(value.get(k), str) and value[k].replace("_", "").isalnum()), "")
                yield from leaves(value, f"{name}[{mark if len(mark) < 24 and topic_marks else ''}]")
    else:
        yield name, body


def told(value):
    """A value to compare: a text as its hash, so that none is kept."""
    return value if isinstance(value, (bool, int)) or value is None else round(value, 3) if isinstance(value, float) else hash(str(value))


topic_marks = True  # a joint's or a sensor's name, as "elbow"; switched off for topics that carry people's things


def masks(body, at):
    """The head's active pads in one `controls/touch_state`, and when the pads were read, in seconds of the lamp's own clock."""
    for source in body.get("sources", []):
        if source.get("source") == "head":
            return source.get("active_mask") or 0, (source.get("observed_us") or at * 1e6) / 1e6
    return 0, at


def main(names, before):
    global topic_marks
    last, changed, numbers, said, pads = {}, collections.defaultdict(list), collections.defaultdict(list), collections.defaultdict(list), []
    first_s = last_s = None
    for name in names:
        begun = None
        for topic, at, body in rows(name):
            # a kept value from before the recording began comes first, with its own old time
            if begun is None and topic == "controls/touch_state":
                begun = at
            if begun is None or at < begun:
                last.update({(topic, field): told(value) for field, value in leaves(body)})
                continue
            first_s, last_s = at if first_s is None else min(first_s, at), at if last_s is None else max(last_s, at)
            topic_marks = topic.split("/")[0] in ("body", "controls", "air", "robot", "camera", "light", "npu", "health")
            if topic == "controls/touch_state":
                mask, read = masks(body, at)
                if not pads or pads[-1][1] != mask:
                    pads.append((at, mask, read))
            said[topic].append(at)
            for field, value in leaves(body):
                key = (topic, field)
                if isinstance(value, (int, float)) and not isinstance(value, bool):
                    kept = numbers[key]
                    if not kept or at - kept[-1][0] >= 1:
                        kept.append((at, float(value)))
                mine = told(value)
                if key in last and last[key] != mine:
                    changed[key].append(at)
                last[key] = mine
    touches, open_since = [], None
    for at, mask, read in pads:
        if mask and open_since is None:
            open_since = [(at, mask, read)]
        elif open_since is not None:
            open_since.append((at, mask, read))
            if not mask:
                touches.append(open_since)
                open_since = None
    clock = lambda s: time.strftime("%H:%M:%S", time.localtime(s)) + f".{int(s * 1000) % 1000:03d}"
    print(f"{(last_s - first_s) / 3600:.2f} h, {len(said)} topics, {len(touches)} touches on the head\n")
    print("| began | pads (1, 2, 3 is both), ms from the first | each pad's length, ms | off the beat of 46.3 |\n|---|---|---|---|")
    for one in touches:
        lengths = []
        for bit in (1, 2, 4, 8):
            on = next((read for _, mask, read in one if mask & bit), None)
            if on is not None:
                lengths.append(1000 * (next(read for _, mask, read in one if read > on and not mask & bit) - on))
        shown = ", ".join(f"{1000 * (read - one[0][2]):.0f}: {mask}" for _, mask, read in one)
        print(f"| {clock(one[0][0])} | {shown} | {', '.join(f'{x:.0f}' for x in lengths)} | {', '.join(f'{abs(x - BEAT * round(x / BEAT)):.0f}' for x in lengths)} |")
    if not touches:
        return 1
    begins, hours = [one[0][0] for one in touches], last_s - first_s

    def chance(times, need_hits=2):
        hits = sum(bisect.bisect_right(times, b + 0.1) > bisect.bisect_left(times, b - before) for b in begins)
        # how much of the whole time lies within such a window behind one of these
        covered, until = 0.0, first_s
        for t in times:
            a, z = max(t - 0.1, until), t + before
            covered += max(0.0, z - a)
            until = max(until, z)
        p = min(1.0, covered / hours)
        tail = sum(math.comb(len(begins), k) * p**k * (1 - p) ** (len(begins) - k) for k in range(hits, len(begins) + 1))
        return hits, p, tail if hits >= need_hits else 1.0

    def table(title, found, tried):
        print(f"\n{title}\n\n| what | before how many of the {len(begins)} | of any moment | by chance |\n|---|---:|---:|---:|")
        for tail, name, hits, p in sorted(found)[:15]:
            print(f"| {name} | {hits} | {100 * p:.1f} % | {tail:.1e} |")
        print(f"\n{tried} looked at: by chance alone the best would be near {1 / max(tried, 1):.0e}. One far below that means something.")

    for title, source in (("**A field changed**", {f"`{t}` {f}": v for (t, f), v in changed.items()}), ("**A topic was said**", {f"`{t}`": v for t, v in said.items()})):
        found = []
        for name, times in source.items():
            if "controls/touch" in name or "controls/gesture" in name or "controls/pet" in name:
                continue
            hits, p, tail = chance(sorted(times))
            if tail < 0.05:
                found.append((tail, name, hits, p))
        table(title, found, len(source))
    print("\n**The minutes from the first touch to the last, against the rest**\n\n| number | then | the rest, middle | the rest, one in twenty to nineteen in twenty |\n|---|---:|---:|---|")
    a, z, found = begins[0] - 60, begins[-1] + 60, []
    for (topic, field), kept in numbers.items():
        if "touch" in topic:
            continue
        then, rest = sorted(v for t, v in kept if a <= t <= z), sorted(v for t, v in kept if not a <= t <= z)
        if len(then) < 5 or len(rest) < 100:
            continue
        middle = then[len(then) // 2]
        beside = (bisect.bisect_left(rest, middle) + bisect.bisect_right(rest, middle)) / 2 / len(rest)
        if min(beside, 1 - beside) < 0.03:
            found.append((min(beside, 1 - beside), f"`{topic}` {field}", middle, rest[len(rest) // 2], rest[len(rest) // 20], rest[len(rest) * 19 // 20]))
    for _, name, middle, usual, low, high in sorted(found)[:25]:
        print(f"| {name} | {middle:g} | {usual:g} | {low:g} to {high:g} |")
    return 0


if __name__ == "__main__":
    given = sys.argv[1:]
    span = float(given[given.index("--before") + 1]) if "--before" in given else 1.5
    runs = [x for i, x in enumerate(given) if x != "--before" and (i == 0 or given[i - 1] != "--before")]
    sys.exit(main(runs, span) if runs else __doc__)
