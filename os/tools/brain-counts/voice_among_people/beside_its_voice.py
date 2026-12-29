#!/usr/bin/env python3
"""beside_its_voice.py FOLDER... : does the ear open a line without a word for the lamp's own voice?

FOLDER is a played list, with its bus.jsonl[.gz] and cases.jsonl[.gz]; hearing/line, hearing/turn, speaker/played. Nothing is recognised here. It only asks how many such lines begin in each minute in which the
lamp sounds, and how many in each minute right beside it in which it's silent: the same room, the same people, the same moments. Every tenth of a second lies in one of two kinds:
  sounds    it sounded within the last BEFORE_US
  silent    it hasn't for QUIET_US, but did or will within NEAR_US
What lies between is left out, and so is all from half a second before a line that was played for it until AFTER_MS behind it: whoever it was played for spoke there. By the clock there are two rooms, before one in
the morning and from one on, when hardly anybody is left. People speak as they like while the lamp speaks and while it doesn't; what comes with its voice alone is its own.

Bars, set before any run, for the hours from one on, over 10 lines without a word and more, and 3 minutes and more of each kind:
  ITS OWN VOICE OPENS THEM   at least three times as many a minute while it sounds
  IT ISN'T ITS VOICE         at most 1.3 times as many
  else                       NOT TO BE SAID
It can miss: as the lamp sounds, the ear may be less keen, and then its own voice is hidden by that. So "it isn't" says no more than that these lines don't come more often with it. The lines with words stand
beside it for just that: were the ear less keen, they'd be fewer. No model, no sound; prints counts alone."""
import bisect, collections, datetime, gzip, importlib.util, json, os, statistics, sys

HERE = os.path.dirname(os.path.abspath(__file__))
spec = importlib.util.spec_from_file_location("voice", os.path.join(HERE, "voice_among_people.py"))
V = importlib.util.module_from_spec(spec)
spec.loader.exec_module(V)
BEFORE_US, QUIET_US, NEAR_US, STEP_US, AFTER_MS = 300_000, 1_500_000, 20_000_000, 100_000, 3_000
ROOMS = ("before one", "from one on")


def clips(folder):
    """When a line was played for the lamp: (from, to), unix ms."""
    path = os.path.join(folder, "cases.jsonl")
    with open(path) if os.path.exists(path) else gzip.open(path + ".gz", "rt") as rows:
        return [(one["from"], one["to"]) for case in map(json.loads, filter(str.strip, rows)) for one in case.get("said") or [] if one.get("from") and one.get("to")]


def count(told, played):
    """(minutes by (room, kind), lines by (room, kind, with words)), on the lamp's own clock."""
    told = sorted(told, key=lambda row: row[0])
    minutes, lines = collections.Counter(), collections.Counter()
    blocks = sorted((body["start_us"], body["end_us"], at) for at, topic, body in told if topic == "speaker/played" and body.get("level", 0) >= V.SOUNDS)
    if not blocks:
        return minutes, lines
    starts, ends = [one[0] for one in blocks], [one[1] for one in blocks]
    # The wall clock behind the lamp's own, for the hour and for what was played.
    wall = statistics.median(at * 1000 - end for _, end, at in blocks)
    spoke = sorted((since * 1000 - wall - 500_000, to * 1000 - wall + AFTER_MS * 1000) for since, to in played)
    begun = [since for since, _ in spoke]

    def kind(us):
        near = bisect.bisect_right(begun, us)
        if any(to >= us for _, to in spoke[max(0, near - 8):near]):
            return None
        last = bisect.bisect_right(starts, us) - 1
        since = us - ends[last] if last >= 0 else None
        if since is not None and since <= BEFORE_US:
            return "sounds"
        until = starts[last + 1] - us if last + 1 < len(starts) else None
        if since is not None and since < QUIET_US or min(gap for gap in (since, until) if gap is not None) > NEAR_US:
            return None
        return "silent"

    def room(us):
        return ROOMS[1 <= datetime.datetime.fromtimestamp((us + wall) / 1e6, V.ZONE).hour < 7]

    first, worded = {}, {}
    for _, topic, body in told:
        if topic == "hearing/turn" and body["state"] == "speaking":
            first.setdefault(body["line"], body["since_us"])
        elif topic == "hearing/line" and body.get("final"):
            worded[body["line"]] = bool(body.get("words"))
    at = starts[0]
    while at < ends[-1]:
        if kind(at):
            minutes[room(at), kind(at)] += STEP_US / 60e6
        at += STEP_US
    for line, since in first.items():
        # Only within the time that was counted, and only what was read to its end.
        if line in worded and starts[0] <= since < ends[-1] and kind(since):
            lines[room(since), kind(since), worded[line]] += 1
    return minutes, lines


def verdict(minutes, lines, room):
    many = [lines[room, kind, False] for kind in ("sounds", "silent")]
    long = [minutes[room, kind] for kind in ("sounds", "silent")]
    if sum(many) < 10 or min(long) < 3:
        return "NOT TO BE SAID: too few"
    sounds, silent = (n / m for n, m in zip(many, long))
    return "ITS OWN VOICE OPENS THEM" if sounds >= 3 * silent else "IT ISN'T ITS VOICE" if sounds <= 1.3 * silent else "NOT TO BE SAID: between"


def main(folders):
    minutes, lines, names = collections.Counter(), collections.Counter(), collections.Counter()
    for folder in folders:
        some, more = count(V.rows(folder), clips(folder))
        minutes.update(some)
        lines.update(more)
        for (room, kind, words), n in more.items():
            if kind == "sounds" and not words:
                names[os.path.basename(folder.rstrip("/"))[:28], room] += n
    print("| room | the lamp | minutes | lines without a word | a minute | lines with words | a minute |\n|---|---|---:|---:|---:|---:|---:|")
    for room in ROOMS:
        for kind in ("sounds", "silent"):
            long = minutes[room, kind]
            a = lambda words: f"{lines[room, kind, words]} | " + (f"{lines[room, kind, words] / long:.2f}" if long else "–")
            print(f"| {room} | {kind} | {long:.1f} | {a(False)} | {a(True)} |")
    print(f"from one on: {verdict(minutes, lines, ROOMS[1])}\nbefore one, by the same bars, to compare: {verdict(minutes, lines, ROOMS[0])}")
    print("without a word while it sounded: " + (", ".join(f"{name} {n}" for (name, _), n in names.most_common()) or "none"))


if __name__ == "__main__":
    main(sys.argv[1:])
