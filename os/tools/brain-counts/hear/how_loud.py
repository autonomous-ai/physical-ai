#!/usr/bin/env python3
"""How loud do people call the lamp, into silence and over its own voice, and are our Macs as loud? Numbers alone: never a word, never a sound.

    how_loud.py PIECE...                                       lists played by a Mac
    how_loud.py --they-said-yes PIECE... [--macs PIECE...]     people, who said yes to their voice being kept; beside them the Macs
        [--from HH:MM:SS --to HH:MM:SS]                        only what lies between, for the people's pieces

A PIECE is a folder of a recording: one file a topic, packed (.gz) or not. It reads name/heard, hearing/line (only whether a line opens
with a call), speaker/played, speaker/volume, ears/level and mic2/over_voice.

Two measures, as no microphone is good for both. Into silence: ears/level, the base's microphone, which doesn't set its own level; the
loudest tenths of a second against the room's quiet. Over the lamp's voice the base hears nothing but the lamp, so there it is the
head's sound with the lamp taken out. That one sets its own level, so it says nothing by itself: it is for people BESIDE Macs, at the
same volume of the lamp. How much people raise their voice is what that difference has more than the one in silence.

It finds the calls that the name's ear or a line's first words show. One the lamp missed altogether isn't among them, so hold the number
of calls against how many were asked for: if some are missing, the softest are, and people look louder than they were."""
import array, base64, bisect, collections, gzip, json, math, os, re, statistics, sys, time

CALL = re.compile(r"^\W*(?:(?:um|uh|oh|okay|ok)\W+)?(?:hey|hi|hello)\W+\w+|^\W*lamp\b", re.I)
SOUNDS = 0.02           # of speaker/played's level: its own pauses are none of its voice
AT_US = re.compile(r'"at_us":\s*(\d+)')


def rows(piece, topic):
    name = os.path.join(piece, topic.replace("/", "_") + ".jsonl")
    for path in (name, name + ".gz"):
        if os.path.exists(path):
            with (gzip.open if path.endswith(".gz") else open)(path, "rt", encoding="utf-8", errors="replace") as lines:
                yield from lines
            return
    print(f"  no {topic} in {os.path.basename(piece.rstrip('/'))}")


def body(line):
    """The header and what the message says; None for a line that is none."""
    try:
        row = json.loads(line)
        said = row.get("payload")
        if not isinstance(said, dict) and "payload_b64" in row:
            said = json.loads(base64.b64decode(row["payload_b64"]))
        return (row["header"], said) if isinstance(said, dict) else None
    except (ValueError, KeyError, TypeError):
        return None


def said(piece, topic):
    return [both for both in map(body, rows(piece, topic)) if both]


def db(power):
    return 10 * math.log10(power / 32768 ** 2 + 1e-12)


def look(piece, since=0, until=10 ** 15):
    """The calls of one piece: when, over its voice or not, how loud, what the name's ear said."""
    found = []
    seen = {}
    for head, name in said(piece, "name/heard"):
        key = name.get("hearing") or head["at_us"]
        at = head["at_us"] - (name.get("ago_ms") or 0) * 1000
        first, score, unix = seen.get(key, (at, 0, head["at_unix_ms"]))
        seen[key] = (min(first, at), max(score, name.get("score") or 0), unix)
    found += [[at, score, unix] for at, score, unix in seen.values()]
    for head, line in said(piece, "hearing/line"):
        if line.get("final") and line.get("start_us") and CALL.match(line.get("words") or ""):
            found.append([line["start_us"], 0, head["at_unix_ms"]])
    calls = []
    for at, score, unix in sorted(found):
        if since <= unix <= until:
            if calls and at - calls[-1][0] < 1_500_000:
                calls[-1][1] = max(calls[-1][1], score)
            else:
                calls.append([at, score])
    played = sorted((one["start_us"], one["end_us"]) for _, one in said(piece, "speaker/played")
                    if (one.get("level") or 0) > SOUNDS and one.get("end_us", 0) > one.get("start_us", 0))
    begins = [one[0] for one in played]

    def sounding(a, z):
        """The share of the time from a to z in which its own voice sounds."""
        near = played[max(0, bisect.bisect_left(begins, a) - 2):bisect.bisect_right(begins, z)]
        return sum(max(0, min(z, e) - max(a, s)) for s, e in near) / (z - a)

    volumes = sorted((head["at_us"], one["volume"]) for head, one in said(piece, "speaker/volume") if "volume" in one)
    levels = sorted((head["at_us"], one["level_db"], one.get("floor_db"), one.get("own_voice")) for head, one in said(piece, "ears/level") if "level_db" in one)
    ears = [one[0] for one in levels]
    wants = [(at - 500_000, at + 900_000) for at, _ in calls]
    # A little of its voice with nobody calling: what is left of it in the head's sound.
    apart = [s for s, _ in played[::200] if all(abs(s - at) > 4_000_000 for at, _ in calls) and sounding(s, s + 1_000_000) > 0.6][:60]
    spans = sorted([(a, z, n) for n, (a, z) in enumerate(wants)] + [(s, s + 1_000_000, -1 - n) for n, s in enumerate(apart)])
    blocks = collections.defaultdict(list)
    first, last = (min(a for a, _, _ in spans), max(z for _, z, _ in spans)) if spans else (1, 0)
    for line in rows(piece, "mic2/over_voice"):
        stamp = AT_US.search(line)
        at = int(stamp[1]) if stamp else 0
        if not first <= at <= last:
            continue
        its = [n for a, z, n in spans if a <= at <= z]
        if its:
            try:
                sound = base64.b64decode(json.loads(line)["payload_b64"])
            except (ValueError, KeyError):
                continue
            pcm = array.array("h", sound[sound.index(b"\n") + 1:])
            if sys.byteorder == "big":
                pcm.byteswap()
            for n in its:
                blocks[n].append(sum(one * one for one in pcm) / max(1, len(pcm)))

    def loud(n, need):
        """The loudest 0.3 s of it: a call fills no window whole, and what is left of the lamp stands between its words."""
        its = sorted(blocks[n])[-15:]
        return db(sum(its) / len(its)) if len(blocks[n]) >= need else None

    out = []
    for n, (at, score) in enumerate(calls):
        over = sounding(at - 200_000, at + 400_000)
        near = levels[bisect.bisect_left(ears, at):bisect.bisect_right(ears, at + 1_200_000)]
        base = None
        if over < 0.05 and near and not any(one[3] for one in near) and near[0][2] is not None:
            top = sorted(one[1] for one in near)[-4:]
            base = sum(top) / len(top) - near[0][2]
        volume = next((v for t, v in reversed(volumes) if t <= at), volumes[0][1] if volumes else None)
        out.append({"over": over > 0.5, "clear": over < 0.05, "head": loud(n, 50), "base": base, "score": score, "volume": volume})
    left = [one for one in (loud(-1 - n, 35) for n in range(len(apart))) if one is not None]
    return out, left


def middle(values):
    values = [one for one in values if one is not None]
    return statistics.median(values) if values else None


def tell(name, all_, left):
    show = lambda one: "  -  " if one is None else f"{one:5.1f}"
    silent, over = [one for one in all_ if one["clear"]], [one for one in all_ if one["over"]]
    print(f"{name}: {len(all_)} calls, {len(silent)} into silence, {len(over)} over its voice")
    base = middle(one["base"] for one in silent)
    print(f"  into silence, over the room's quiet, at the base: {show(base)} dB" + spread([one["base"] for one in silent]))
    heads = {}
    for volume in sorted({one["volume"] for one in over}, key=lambda v: (v is None, v)):
        its = [one for one in over if one["volume"] == volume]
        heads[volume] = middle(one["head"] for one in its)
        print(f"  over its voice at {volume}: {show(heads[volume])} dBFS in the head's sound" + spread([one["head"] for one in its])
              + f"; its name at 0.5: {sum(one['score'] >= 0.5 for one in its)} of {len(its)}")
    print(f"  what is left of its voice there with nobody calling: {show(middle(left))} dBFS ({len(left)} s)")
    return base, heads


def spread(values):
    values = sorted(one for one in values if one is not None)
    return f" ({values[0]:.0f} to {values[-1]:.0f}, {len(values)})" if values else ""


def main(args):
    yes = "--they-said-yes" in args
    if not yes and "--macs" in args:
        sys.exit("people's pieces are read only with --they-said-yes: each of them said yes to their voice being kept")
    since = until = None
    for name in ("--from", "--to"):
        if name in args:
            at = args.index(name)
            clock = args[at + 1]
            del args[at:at + 2]
            since, until = (clock, until) if name == "--from" else (since, clock)
    args = [one for one in args if one != "--they-said-yes"]
    cut = args.index("--macs") if "--macs" in args else len(args)
    sides = [("people" if yes else "a Mac", args[:cut]), ("Macs", args[cut + 1:])]
    got = []
    for name, pieces in sides:
        if not pieces:
            continue
        calls, left = [], []
        for piece in pieces:
            bounds = (0, 10 ** 15)
            if (since or until) and name != "Macs":
                day = next((head["at_unix_ms"] for head, _ in said(piece, "speaker/volume")), None) or time.time() * 1000
                at = lambda clock: time.mktime(time.strptime(time.strftime("%Y-%m-%d ", time.localtime(day / 1000)) + clock, "%Y-%m-%d %H:%M:%S")) * 1000
                bounds = (at(since) if since else 0, at(until) if until else 10 ** 15)
            one, rest = look(piece, *bounds)
            calls, left = calls + one, left + rest
        got.append(tell(name, calls, left))
    if len(got) == 2:
        (base, heads), (mac, macs) = got
        silent = None if base is None or mac is None else base - mac
        print("people against the Macs:" + (f" {silent:+.1f} dB into silence" if silent is not None else " no call into silence on both sides"))
        for volume in heads:
            if heads[volume] is not None and macs.get(volume) is not None:
                over = heads[volume] - macs[volume]
                print(f"  over its voice at {volume}: {over:+.1f} dB" + (f", so they raise their voice by {over - silent:+.1f} dB more than a Mac, which doesn't" if silent is not None else ""))
            else:
                print(f"  over its voice at {volume}: no Mac beside it at that volume")


if __name__ == "__main__":
    if len(sys.argv) < 2 or sys.argv[1] in ("-h", "--help"):
        sys.exit(__doc__)
    main(sys.argv[1:])
