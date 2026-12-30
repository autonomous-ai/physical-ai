#!/usr/bin/env python3
"""How loud do people call the lamp, do they raise their voice when it speaks, and are our Macs as loud? From numbers alone: no sound is read.

    how_loud.py PIECE... [--macs PIECE...]        the people's pieces, and beside them those of lists a Mac played
        [--from HH:MM:SS --to HH:MM:SS]           only calls that began between, in the people's pieces

A PIECE is a folder of a recording: one file a topic, packed (.gz) or not. It reads ears/level, name/heard, hearing/line (only whether a line
opens with a call), speaker/played and speaker/volume.

All of it is the base's microphone (ears/level), which doesn't set its own level: the four loudest tenths of a second, over the room's quiet.
- The call, where the lamp is silent.
- The rest of what they say, from 1.2 to 3 s after the call began. Where the call fell into the lamp's voice that is the first of them the base
  can hear: before that it hears nothing but the lamp. Louder than the rest of a call into silence, and they had raised their voice.
A Mac doesn't raise its voice, so what the second one says of a Mac is how far the measure itself is off.

It finds the calls that the name's ear or a line's first words show. If fewer are in it than were said, the softest are missing, and people
look louder than they were."""
import base64, bisect, gzip, json, os, re, statistics, sys, time

CALL = re.compile(r"^\W*(?:(?:um|uh|oh|okay|ok)\W+)?(?:hey|hi|hello)\W+\w+|^\W*lamp\b", re.I)
SOUNDS = 0.02           # of speaker/played's level: its own pauses are none of its voice
S = 1_000_000
CALLING, RESTING = (0, 1.2), (1.2, 3.0)


def said(piece, topic):
    """The header and what each message of a topic says. A line that is none, as the last of a recorder that was stopped, is passed over."""
    name = os.path.join(piece, topic.replace("/", "_") + ".jsonl")
    path = next((path for path in (name, name + ".gz") if os.path.exists(path)), None)
    if not path:
        print(f"  no {topic} in {os.path.basename(piece.rstrip('/'))}")
        return []
    found = []
    with (gzip.open if path.endswith(".gz") else open)(path, "rt", encoding="utf-8", errors="replace") as lines:
        for line in lines:
            try:
                row = json.loads(line)
                says = row.get("payload")
                if not isinstance(says, dict) and "payload_b64" in row:
                    says = json.loads(base64.b64decode(row["payload_b64"]))
                if isinstance(says, dict):
                    row["header"]["at_us"], row["header"]["at_unix_ms"]
                    found.append((row["header"], says))
            except (ValueError, KeyError, TypeError, EOFError):
                continue
    return found


def look(piece, bounds):
    """The calls of one piece: over its voice or not, how loud, how loud what follows, what the name's ear said."""
    accounts, seen, clock = [], {}, None
    for head, name in said(piece, "name/heard"):
        clock = head["at_unix_ms"] * 1000 - head["at_us"]
        key = name.get("hearing") or head["at_us"]
        at, score = seen.get(key, (head["at_us"], 0))
        seen[key] = (min(at, head["at_us"] - (name.get("ago_ms") or 0) * 1000), max(score, name.get("score") or 0))
    accounts += seen.values()
    for head, line in said(piece, "hearing/line"):
        clock = head["at_unix_ms"] * 1000 - head["at_us"]
        if line.get("final") and line.get("start_us") and CALL.match(line.get("words") or ""):
            accounts.append((line["start_us"], 0))
    calls = []
    for at, score in sorted(accounts):
        if calls and at - calls[-1][0] < 1.5 * S:
            calls[-1][1] = max(calls[-1][1], score)
        else:
            calls.append([at, score])
    # By when the call was said, joined, and not by when somebody reported it.
    since, until = bounds(clock) if calls else (0, 0)
    calls = [(at, score) for at, score in calls if since <= at <= until]
    played = sorted((one["start_us"], one["end_us"]) for _, one in said(piece, "speaker/played")
                    if (one.get("level") or 0) > SOUNDS and one.get("end_us", 0) > one.get("start_us", 0))
    begins = [one[0] for one in played]

    def sounding(a, z):
        """The share of the time from a to z in which its own voice sounds."""
        near = played[max(0, bisect.bisect_left(begins, a) - 2):bisect.bisect_right(begins, z)]
        return sum(max(0, min(z, e) - max(a, s)) for s, e in near) / (z - a)

    volumes = sorted((head["at_us"], one["volume"]) for head, one in said(piece, "speaker/volume") if "volume" in one)
    levels = sorted(((head["at_us"], one["level_db"], one.get("floor_db"), bool(one.get("own_voice"))) for head, one in said(piece, "ears/level")
                     if "level_db" in one), key=lambda one: one[0])
    ears = [one[0] for one in levels]

    def loud(at, span):
        """None where the lamp was in all of it, or where the room's quiet isn't known."""
        near = levels[bisect.bisect_left(ears, at + span[0] * S):bisect.bisect_right(ears, min(until, at + span[1] * S))]
        near = [one for one in near if not one[3] and one[2] is not None]
        return statistics.fmean(sorted(one[1] - one[2] for one in near)[-4:]) if len(near) >= 4 else None

    out = []
    for at, score in calls:
        over = sounding(at - 0.2 * S, at + 0.4 * S)
        if over > 0.5 or over < 0.05:
            out.append({"over": over > 0.5, "call": loud(at, CALLING) if over < 0.05 else None, "rest": loud(at, RESTING), "score": score,
                        "volume": next((v for t, v in reversed(volumes) if t <= at), None)})
    return out


def middle(values):
    values = [one for one in values if one is not None]
    return statistics.median(values) if values else None


def show(values):
    values = sorted(one for one in values if one is not None)
    return f"{statistics.median(values):.1f} dB ({values[0]:.0f} to {values[-1]:.0f}, {len(values)} calls)" if values else "not known"


def tell(name, calls):
    silent, over = [one for one in calls if not one["over"]], [one for one in calls if one["over"]]
    print(f"{name}: {len(silent)} calls into silence, {len(over)} into its voice; all over the room's quiet, at the base")
    print(f"  the call, into silence: {show([one['call'] for one in silent])}")
    print(f"  what they say after it: into silence {show([one['rest'] for one in silent])}")
    rest = middle(one["rest"] for one in silent)
    raised = {}
    for volume in sorted({one["volume"] for one in over}, key=lambda v: (v is None, v)):
        its = [one for one in over if one["volume"] == volume]
        louder = middle(one["rest"] for one in its)
        raised[volume] = None if louder is None or rest is None else louder - rest
        print(f"    after a call into its voice at {'a volume nobody told' if volume is None else volume}: {show([one['rest'] for one in its])}"
              + (f", so {raised[volume]:+.1f} dB" if raised[volume] is not None else "") + f"; its name heard {sum(one['score'] >= 0.5 for one in its)} of {len(its)}")
    return middle(one["call"] for one in silent), raised


def main(args):
    clocks = {"--from": None, "--to": None}
    for name in clocks:
        if name in args:
            at = args.index(name)
            clocks[name] = args[at + 1]
            del args[at:at + 2]
    cut = args.index("--macs") if "--macs" in args else len(args)

    def between(clock):
        """The bounds on the lamp's own clock, by the day the recording ends on."""
        day = time.strftime("%Y-%m-%d ", time.localtime((clock + last["at_us"]) / S))
        on = lambda told: time.mktime(time.strptime(day + told, "%Y-%m-%d %H:%M:%S")) * S - clock
        return (on(clocks["--from"]) if clocks["--from"] else 0, on(clocks["--to"]) if clocks["--to"] else 10 ** 18)

    got = []
    for name, pieces in (("people" if cut < len(args) else "calls", args[:cut]), ("Macs", args[cut + 1:])):
        calls = []
        for piece in pieces:
            heads = [head for topic in ("name/heard", "hearing/line") for head, _ in said(piece, topic)] if any(clocks.values()) and name != "Macs" else []
            last = max(heads, key=lambda head: head["at_us"]) if heads else None
            calls += look(piece, between if last else lambda _: (0, 10 ** 18))
        if pieces:
            got.append(tell(name, calls))
    if len(got) == 2:
        (call, raised), (mac, macs) = got
        print("people against the Macs: " + ("no call into silence on both sides" if None in (call, mac) else f"{call - mac:+.1f} dB into silence"))
        for volume, by in raised.items():
            off = macs.get(volume)
            if volume is None or by is None or off is None:
                print(f"  how far they raise their voice at {'a volume nobody told' if volume is None else volume}: no Mac beside it at that volume, or too little to hear")
            else:
                print(f"  they raise their voice over its own at {volume} by {by - off:+.1f} dB (a Mac's {off:+.1f} taken off)")


if __name__ == "__main__":
    if len(sys.argv) < 2 or sys.argv[1] in ("-h", "--help"):
        sys.exit(__doc__)
    main(sys.argv[1:])
