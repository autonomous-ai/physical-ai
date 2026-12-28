#!/usr/bin/env python3
"""Lines the ear began though nobody was there: what does the lamp's other ear say was sounding, and does it come from outside or from the lamp itself?

    python3 -B -I what_sounded.py [--from HH:MM] [--to HH:MM] [--split HH:MM] RUN...   |   what_sounded.py --try

RUN: a folder with a file a topic, bus.jsonl[.gz] or day.*.jsonl[.gz], or such a file; {"t", "at", "b"} a line, or `pai-bus record`'s own. It wants hearing/turn (or
hearing/line), ears/classes, ears/level, and takes speaker/volume, act/progress, body/joint_states where they are. No model, no sound; no word is printed.

What each answer means, written before any run:
  - the base's microphone louder while a line is open than between lines, by 1 dB and more in the middle: something in the room sounded.
    No louder: what opens them is in the head's microphone alone, or too soft for the base.
  - the same first kind of sound in over half of all windows, in lines and between: a steady noise, and a line has nothing of its own.
  - a kind much more often in lines than between them: that is what they are.
  - a pace that comes again: a clock outside keeps its beat whatever the ear does, so a late begin is made up by the next one (one interval against
    the next: near -0.5), and ten of them together are no less even than one. The ear's own round, opened anew each time by a noise that never
    ends, forgets when it was late: near 0, and ten together are some 3 times less even. A sound outside that is only roughly even looks like that too.
  - the arm: its joints quicker in the half second before a line begins than at moments taken evenly, by half and more: the lamp hears itself.
    And if its own rhythm (how the joints' speed comes again) is the lines' rhythm, that is said twice over. Else it isn't the arm.
  - a line begins as soon as the last is over (the gap between them within 0.5 s in over half): one noise cut in pieces, no single sounds."""
import argparse, base64, bisect, collections, datetime, glob, gzip, json, os, statistics, sys

ZONE = datetime.timezone(datetime.timedelta(hours=7))
TOPICS = ("hearing/turn", "hearing/line", "ears/classes", "ears/level", "act/progress", "body/joint_states")
PLACE = ("Silence", "Inside", "Outside", "Echo")


def rows(names):
    files = []
    for name in names:
        files += sorted(glob.glob(os.path.join(name, "**", "*.jsonl*"), recursive=True)) if os.path.isdir(name) else [name]
    for name in files:
        with (gzip.open if name.endswith(".gz") else open)(name, "rt", encoding="utf-8", errors="replace") as file:
            for text in file:
                if not any(topic in text[:600] for topic in TOPICS):
                    continue
                try:
                    one = json.loads(text)
                    head = one.get("header")
                    topic, at = (head["topic"], head["at_unix_ms"]) if head else (one["t"], one["at"])
                    if topic in TOPICS:
                        body = json.loads(base64.b64decode(one["payload_b64"])) if head else one["b"]
                        if isinstance(body, dict):
                            yield at, topic, body
                except (ValueError, KeyError, TypeError):
                    continue


def clock(at):
    return datetime.datetime.fromtimestamp(at / 1000, ZONE).strftime("%H:%M:%S")


def middle(values, digits=1):
    return round(statistics.median(values), digits) if values else None


def lines_of(by):
    """Each line's (first told, last told), on the clock of the record."""
    spans = {}
    for topic in ("hearing/turn", "hearing/line"):
        for at, body in by[topic]:
            if line := body.get("line"):
                first, last = spans.get(line, (at, at))
                spans[line] = (min(first, at), max(last, at))
    return sorted(spans.values())


def beat(starts):
    """The best fixed beat between 1 and 10 s, and how many beginnings lie within 0.2 s of it."""
    best = (0, 0)
    if len(starts) < 20:
        return best
    for ms in range(1000, 10001, 10):
        slots = collections.Counter(int((at % ms) // 100) for at in starts)
        most = max(sum(slots[(slot + d) % max(1, ms // 100)] for d in range(4)) for slot in range(ms // 100))
        share = most / len(starts) - 400 / ms
        best = max(best, (share, ms))
    return best


def pace(starts, say):
    """Whether what paces the lines keeps a beat of its own or begins anew with each line. Only stretches with no line left out."""
    gaps = [b - a for a, b in zip(starts, starts[1:])]
    if len(gaps) < 40:
        return None
    usual = statistics.median(gaps)
    even = [abs(gap - usual) <= 0.25 * usual for gap in gaps]
    pairs = [(a - usual, b - usual) for a, b, x, y in zip(gaps, gaps[1:], even, even[1:]) if x and y]
    kept = [gap for gap, x in zip(gaps, even) if x]
    tens = [sum(gaps[i:i + 10]) for i in range(len(gaps) - 9) if all(even[i:i + 10])]
    if len(pairs) < 30:
        return None
    ma, mb = (sum(pair[k] for pair in pairs) / len(pairs) for k in (0, 1))
    with_next = sum((a - ma) * (b - mb) for a, b in pairs) / max(1e-9, (sum((a - ma) ** 2 for a, _ in pairs) * sum((b - mb) ** 2 for _, b in pairs)) ** 0.5)
    one, ten = statistics.pstdev(kept), statistics.pstdev(tens) if len(tens) > 9 else None
    say(f"- the pace: {len(kept)} of {len(gaps)} intervals within a quarter of {usual:.0f} ms, they differ by {one:.0f} ms; one against the next {with_next:+.2f}; "
        + (f"ten together differ by {ten:.0f} ms, {ten / max(one, 1e-9):.1f} times one" if ten else "too few tens in a row"))
    return with_next, ten and ten / max(one, 1e-9)


def arm(by, starts, since, until, say):
    """How quick the arm was just before a line began, against moments taken evenly; and after how long its quick moments come again."""
    joints = [(at, body) for at, body in by["body/joint_states"] if since <= at < until]
    if len(joints) < 100 or not starts:
        return None
    times, names = [at for at, _ in joints], joints[0][1].get("name", [])
    def quick(body):
        return [abs(value) for value in body.get("velocity", [])]
    def before(at):
        a, b = bisect.bisect_left(times, at - 500), bisect.bisect_right(times, at + 100)
        found = [quick(body) for _, body in joints[a:b]]
        return [max(one[i] for one in found) for i in range(min(map(len, found)))] if found else None
    evenly = [since + (until - since) * n / 1000 for n in range(1000)]
    mine, others = [q for q in map(before, starts) if q], [q for q in map(before, evenly) if q]
    if not mine or not others:
        return None
    mean = lambda rows, i: sum(row[i] for row in rows) / len(rows)
    for i, name in enumerate(names):
        a, b = mean(mine, i), mean(others, i)
        moving = [sum(row[i] >= 0.05 for row in rows) * 100 // len(rows) for rows in (mine, others)]
        say(f"- the arm, {name}: before a line {a:.3f} rad/s, evenly {b:.3f}" + (f" ({a / b:.2f} times)" if b > 0.001 else "") + f"; moving {moving[0]} against {moving[1]} of 100")
    # Its speed, ten times a second, laid over itself so much later.
    slots = [0.0] * int((until - since) // 100 + 1)
    for at, body in joints:
        slot = int((at - since) // 100)
        slots[slot] = max(slots[slot], sum(quick(body)))
    level = sum(slots) / len(slots)
    flat = [value - level for value in slots]
    whole = sum(value * value for value in flat) or 1.0
    again = {lag: sum(a * b for a, b in zip(flat, flat[lag:])) / whole for lag in range(10, 81)}
    peaks = [lag for lag in range(11, 80) if again[lag] >= again[lag - 1] and again[lag] > again[lag + 1]]
    best = sorted(peaks, key=again.get, reverse=True)[:3]
    say("- the arm's own rhythm: " + (", ".join(f"{lag / 10:.1f} s ({again[lag]:.2f})" for lag in best) or "none"))
    return mean(mine, 0) / max(0.001, mean(others, 0)), best


def told(by, since, until, say):
    spans = [(a, b) for a, b in lines_of(by) if since <= a < until]
    minutes = (until - since) / 60_000
    say(f"\n## {clock(since)} to {clock(until)}: {len(spans)} lines, {len(spans) / minutes:.1f} a minute")
    if not spans:
        return None
    # A window is a second long and told some 60 ms after its end: it belongs to a line it has half a second in common with.
    def inside(at, back):
        return any(a - 300 <= at and at - back <= b for a, b in spans)
    kinds, scores, counts = {True: collections.Counter(), False: collections.Counter()}, {True: [], False: []}, collections.Counter()
    for at, body in by["ears/classes"]:
        if since <= at < until and body.get("status") == "scored":
            where = inside(at, 600)
            named = [kind for kind in body.get("kinds", []) if not kind["name"].startswith(PLACE)]
            counts[where] += 1
            if named:
                kinds[where][named[0]["name"]] += 1
                scores[where].append(named[0]["score"])
    for where, name in ((True, "while a line was open"), (False, "between lines")):
        most = ", ".join(f"{kind} {n * 100 // max(1, counts[where])} %" for kind, n in kinds[where].most_common(5))
        say(f"- the base's microphone, {name}: {counts[where]} windows, first kind: {most or 'none'}; how sure, in the middle {middle(scores[where], 2)}")
    loud = {True: collections.defaultdict(list), False: collections.defaultdict(list)}
    for at, body in by["ears/level"]:
        if since <= at < until:
            for key, value in body.items():
                if key.endswith(("db", "dbfs")) and isinstance(value, (int, float)):
                    loud[inside(at, 200)][key].append(value)
    for key in sorted({*loud[True], *loud[False]}):
        a, b = middle(loud[True][key]), middle(loud[False][key])
        say(f"- `ears/level` {key}: open {a}, between {b}" + (f", {a - b:+.1f} dB" if a is not None and b is not None else ""))
    gaps = [b[0] - a[1] for a, b in zip(spans, spans[1:])]
    starts = [a for a, _ in spans]
    share, ms = beat(starts)
    say(f"- from one line's end to the next one's begin: {middle(gaps, 0)} ms in the middle, {sum(gap <= 500 for gap in gaps)} of {len(gaps)} within 0.5 s")
    say(f"- from begin to begin: {middle([b - a for a, b in zip(starts, starts[1:])], 0)} ms in the middle; best beat {ms / 1000:.2f} s, {share * 100:.0f} in 100 more on it than by chance")
    gone = sorted(b - a for a, b in zip(starts, starts[1:]))
    if len(gone) >= 10:
        say("- those, at 10, 25, 50, 75, 90 of 100: " + ", ".join(str(gone[len(gone) * part // 100]) for part in (10, 25, 50, 75, 90)) + " ms")
    pace(starts, say)
    arm(by, starts, since, until, say)
    acts = collections.Counter(str(body.get("kind")) for at, body in by["act/progress"] if since <= at < until and body.get("status") == "started")
    say("- acts begun: " + (", ".join(f"{kind} {n} ({n / minutes:.1f} a minute)" for kind, n in acts.most_common()) or "none"))
    moves = [at for at, body in by["act/progress"] if since <= at < until]
    if moves:
        say(f"- a line that began within 1 s of an act's word: {sum(any(-200 <= a - m <= 1000 for m in moves) for a in starts)} of {len(starts)}")
    return len(spans), kinds, share, ms


def count(all_rows, split=None, say=print):
    by, seen = collections.defaultdict(list), set()
    for at, topic, body in sorted(all_rows, key=lambda row: row[0]):
        key = (topic, at, json.dumps(body, sort_keys=True))
        if key not in seen:
            seen.add(key); by[topic].append((at, body))
    say("in it: " + ", ".join(f"{topic} {len(by[topic])}" for topic in TOPICS))
    if not by["hearing/turn"] and not by["hearing/line"]:
        say("no lines in it"); return []
    every = [at for topic in by for at, _ in by[topic]]
    since, until = min(every), max(every) + 1
    cut = next((at for at in range(since - since % 1000, until, 1000) if split and clock(at)[:5] == split), None)
    return [told(by, a, b, say) for a, b in ([(since, cut), (cut, until)] if cut else [(since, until)])]


def trying():
    quiet = lambda *_: None
    t0 = 1_798_300_000_000
    turn = lambda n, at, state: (t0 + at, "hearing/turn", {"line": f"l{n}", "state": state})
    kind = lambda at, name: (t0 + at, "ears/classes", {"status": "scored", "kinds": [{"name": "Inside, small room", "score": 0.9}, {"name": name, "score": 0.3}]})
    # A tick each 3 s, heard as such in its lines alone.
    day = [row for n in range(60) for row in (turn(n, n * 3000, "speaking"), turn(n, n * 3000 + 700, "over"), kind(n * 3000 + 500, "Tick"), kind(n * 3000 + 2000, "Hum"))]
    (lines, kinds, share, ms), = count(day, say=quiet)
    assert lines == 60 and kinds[True] == {"Tick": 60} and kinds[False] == {"Hum": 60}, kinds
    assert share > 0.6 and ms % 1000 < 20 or ms % 1000 > 980 or ms == 1500, (share, ms)
    # An arm that breathes each 3 s, quick as each line begins.
    joint = lambda at: (t0 + at, "body/joint_states", {"name": ["elbow"], "velocity": [0.3 if at % 3000 >= 2700 else 0.0]})
    by = collections.defaultdict(list)
    for at, topic, body in day + [joint(at) for at in range(0, 180_000, 80)]:
        by[topic].append((at, body))
    times, rhythm = arm(by, [t0 + n * 3000 for n in range(1, 60)], t0, t0 + 180_000, quiet)
    assert times > 1.5 and 30 in rhythm, (times, rhythm)
    import random
    r = random.Random(2)
    beaten = pace([t0 + n * 2681.3 + r.gauss(0, 60) for n in range(700)], quiet)
    at, anew = t0, []
    for _ in range(700):
        anew.append(at); at += 2681 + r.gauss(0, 85)
    anew = pace(anew, quiet)
    assert beaten[0] < -0.4 and beaten[1] < 1.3 and abs(anew[0]) < 0.12 and anew[1] > 2.2, (beaten, anew)
    r, at, loose = random.Random(1), 0, []
    for n in range(200):
        loose += [turn(n, at, "speaking"), turn(n, at + 400, "over")]; at += 1000 + int(r.random() * 4000)
    assert count(loose, say=quiet)[0][2] < 0.2, "no beat where there is none"
    print("ok")


if __name__ == "__main__":
    ask = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ask.add_argument("runs", nargs="*"); ask.add_argument("--from", dest="since"); ask.add_argument("--to", dest="until"); ask.add_argument("--split"); ask.add_argument("--try", dest="trying", action="store_true")
    given = ask.parse_args()
    if given.trying:
        trying(); sys.exit()
    def within(at):  # Over midnight too.
        now = clock(at)[:5]
        a, b = given.since or "00:00", given.until or "24:00"
        return a <= now < b if a <= b else now >= a or now < b
    count((row for row in rows(given.runs) if within(row[0])), given.split)
