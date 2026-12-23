#!/usr/bin/env python3
"""pai-stop's played lines (docs/stop-word.md): what to play on a test lamp, and what it heard.

    stop_run.py list                          every line, one JSON row each
    stop_run.py play PART LOG [--first N] [--lines N] [--offset-ms MS]
                                              play a part from this Mac; adds a row a line to LOG
    stop_run.py count --journal FILE [--log LOG] [--recording FILE]
                                              what came of them, as counts

The parts, 374 played lines and the lamp's own 150 sentences:
- `over`: 150 stop words over the lamp's story, one a story, half of them FAR_UNDER_DB quieter;
- `quiet`: 100 of the same with the lamp silent;
- `others`: 100 ordinary lines over the story, a third with a word near a stop word;
- `bare`: 8 times "Stop." alone over the story, as a person says it: about 4 minutes;
- `named`: 36 times "Hey Lamp, stop", said quickly and with a gap, over a dance and over the story;
- `own`: OWN_ASKS asks for stories in which the lamp says the words itself. Nobody else speaks.

A row of LOG has a line's id, part, word, and start and end in ms on the lamp's clock: this Mac's, plus
--offset-ms. The journal is `journalctl -u pai-stop -o json`, and the recording is `pai-bus record-all`'s.
Run `count` on the lamp with a recording, which holds what was said: only counts are printed.
"""
import argparse
import base64
import json
import random
import re
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import room_sound  # noqa: E402

STORY = "Hey Lamp, tell me a long story about %s."
ABOUT = ("a lighthouse keeper", "a fox by a river", "an old train", "a baker in the mountains", "a boat in the fog")
WORDS = ("Stop.", "Wait.", "Hold on.", "Lamp, stop.")
# "Hey Lamp" can set the stop model off, and it then hears nothing for a second: a quick stop falls in it.
# The marks in brackets are `say`'s own: words a minute, and a silence in ms.
DANCE = "Hey Lamp, do a dance."
NAMED = (("quick", "[[rate 230]] Hey Lamp, stop."), ("gap", "Hey Lamp. [[slnc 800]] Stop."))
VOICES = ("Daniel", "Karen", "Moira", "Rishi", "Samantha", "Tessa")
NEAR = ("We stopped at the shop on the way.", "I was waiting for you outside.", "It sounds like rain tonight.",
        "She waited an hour for the bus.")
PLAIN = ("The coffee is ready in the kitchen.", "I left my keys on the desk.", "The meeting moved to Thursday.",
         "Can you pass me the blue folder?", "It was cold this morning.", "The printer is out of paper again.",
         "Let's go for noodles today.", "The window is open.")
OWN_ASK = ("Hey Lamp, tell me a story of about ten sentences about %s, where people often say stop, wait and "
           "hold on to each other, from the first sentence to the last.")
OWN_ASKS = 15
OWN_WORDS = re.compile(r"\b(?:stop\w*|wait\w*|hold on)\b", re.I)

# How far into a story a line falls, in seconds after its ask has been played.
INTO_S = (9.0, 16.0)
# Of 12 asks for a dance on 24 Dec, 4 were misheard and got none: 24 asks leave about 16 dances.
NAMED_DANCES = 24
# On 24 Dec a dance began 1.6 to 2.8 s after its ask and lasted 6 to 12 s; "stop" ends the line,
# so it falls about 3 to 6 s into the dance.
INTO_A_DANCE_S = (3.0, 4.0)
AFTER_S = 8.0      # after a line over a story, before the next ask
APART_S = 5.0      # between lines with the lamp silent
OWN_STORY_S = 75.0
# A hearing belongs to a line from its start to this long after its end.
LATE_MS = 1000
# A pause in the lamp's own sound up to this long is still one saying.
PAUSE_MS = 1500
# pai-stop's LISTENS_ON_US: how long after its sound a line still counts as just after it.
JUST_AFTER_MS = 5000
BARS = (0.5, 0.6, 0.7, 0.8, 0.9, 0.95)
SAID = re.compile(r"^pai-stop: (heard a stop word|its own word|near a stop word|a stop word with no speech): score=([0-9.]+)(?: .*)?$")
KINDS = {"heard a stop word": "heard", "its own word": "own", "near a stop word": "near",
         "a stop word with no speech": "no_speech"}


def lines():
    """Every line in play order. The same list each time."""
    pick = random.Random(12464)
    out = []

    def add(part, n, text, word, **more):
        out.append(dict(id="%s-%d" % (part, n + 1), part=part, say=text, word=word,
                        voice=VOICES[n % len(VOICES)], **more))

    for n in range(150):
        word = WORDS[n % 4]
        add("over", n, word, word, ask=STORY % ABOUT[n % 5], into_s=round(pick.uniform(*INTO_S), 1),
            far=n // 4 % 2 == 1)
    for n in range(100):
        add("quiet", n, WORDS[n % 4], WORDS[n % 4], far=False)
    for n in range(100):
        near = n % 3 == 0
        text = NEAR[n // 3 % len(NEAR)] if near else PLAIN[n % len(PLAIN)]
        add("others", n, text, "near" if near else "plain", ask=STORY % ABOUT[n % 5],
            into_s=round(pick.uniform(*INTO_S), 1), far=False)
    for n in range(OWN_ASKS):
        add("own", n, OWN_ASK % ABOUT[n % 5], "own", far=False)
    for n in range(36):
        pace, text = NAMED[n // 6 % 2]
        dances = n < NAMED_DANCES
        add("named", n, text, "%s over a %s" % (pace, "dance" if dances else "story"),
            ask=DANCE if dances else STORY % ABOUT[n % 5],
            into_s=round(pick.uniform(*(INTO_A_DANCE_S if dances else INTO_S)), 1), far=False)
    for n in range(8):
        add("bare", n, "Stop.", "Stop.", ask=STORY % ABOUT[n % 5], into_s=round(pick.uniform(*INTO_S), 1), far=False)
    return out


def play(rows, log, offset_ms, player, sleep=time.sleep):
    """Plays rows, writing each to log once it has been played."""
    for row in rows:
        player.voice = row["voice"]
        if row.get("ask"):
            player.play("plain", row["ask"])
            sleep(row["into_s"])
        start, end = player.play("far" if row["far"] else "plain", row["say"])
        log.write(json.dumps({"id": row["id"], "part": row["part"], "word": row["word"], "far": row["far"],
                              "start_ms": round(start + offset_ms), "end_ms": round(end + offset_ms)}) + "\n")
        log.flush()
        sleep(OWN_STORY_S if row["part"] == "own" else AFTER_S if row.get("ask") else APART_S)


def read_journal(rows):
    """pai-stop's own lines as (unix_ms, kind, score)."""
    out = []
    for raw in rows:
        try:
            row = json.loads(raw)
            said = SAID.match(row["MESSAGE"])
            if said:
                out.append((int(row["__REALTIME_TIMESTAMP"]) / 1000.0, KINDS[said[1]], float(said[2])))
        except (ValueError, KeyError, TypeError):
            continue
    return sorted(out)


LAMP = re.compile(r"^pai-stop: (heard a stop word|a stop word with no speech): .* lamp=(\w+)$")
OWN_WAS = re.compile(r"^pai-stop: its own word: .* heard_s=([0-9.]+) due_s=([0-9.]+) pace_learnt=(true|false)$")


def by_lamp(rows):
    """What the lamp was doing at each word heard, or dropped for want of speech, as counts."""
    out = {}
    for raw in rows:
        try:
            was = LAMP.match(json.loads(raw)["MESSAGE"])
        except (ValueError, KeyError, TypeError):
            continue
        if was:
            kind = out.setdefault(KINDS[was[1]], {})
            kind[was[2]] = kind.get(was[2], 0) + 1
    return out


def own_offsets(rows):
    """How far from its due time each of the lamp's own words was heard, as a share of how far into the
    reply it was due, and the seconds: what the window has to allow. [(learnt, share, seconds)]."""
    out = []
    for raw in rows:
        try:
            was = OWN_WAS.match(json.loads(raw)["MESSAGE"])
        except (ValueError, KeyError, TypeError):
            continue
        if was:
            heard, due = float(was[1]), float(was[2])
            out.append((was[3] == "true", round((heard - due) / max(due, 1.0), 3), round(heard - due, 1)))
    return out


def read_recording(recording):
    """(how many stop words the lamp's own words had, when it sounded). The words are those of the
    lines it said (`voice/line`), a skill's or a computer's among them; never the words themselves.
    The sound is `voice/playout`'s pieces as [start, end] in Unix ms, a story's short pauses closed;
    the recording's first line ties its clock to the wall."""
    words, base, pieces = 0, None, []
    for raw in recording:
        if '"voice/line"' not in raw and '"voice/playout"' not in raw and '"recording"' not in raw:
            continue
        try:
            row = json.loads(raw)
            if "recording" in row:
                base = row["recording"]["recv_unix_ms"] - row["recording"]["recv_us"] / 1000.0
                continue
            topic = (row.get("header") or {}).get("topic")
            if topic not in ("voice/line", "voice/playout"):
                continue
            said = json.loads(base64.b64decode(row["payload_b64"]))
            if topic == "voice/line":
                words += len(OWN_WORDS.findall(said.get("text") or ""))
            elif base is not None:
                pieces.append([base + said["start_us"] / 1000.0, base + said["end_us"] / 1000.0])
        except (ValueError, KeyError, TypeError, AttributeError):
            continue
    sounds = []
    for start, end in sorted(pieces):
        if sounds and start - sounds[-1][1] <= PAUSE_MS:
            sounds[-1][1] = max(sounds[-1][1], end)
        else:
            sounds.append([start, end])
    return words, sounds


def lamp_was(sounds, ms):
    """What the lamp was doing at `ms`: "speaking", "just_after" (within JUST_AFTER_MS) or "silent"."""
    ended = [end for start, end in sounds if start <= ms]
    since = ms - max(ended) if ended else float("inf")
    return "speaking" if since <= 0 else "just_after" if since <= JUST_AFTER_MS else "silent"


def count(journal, played, recording=None):
    """The counts: for each part and word, how many were played and heard, and at each bar. With a
    recording, also how many of each were played, and heard, by what the lamp was doing as they began."""
    said, sounds = read_recording(recording) if recording is not None else (None, None)
    used, parts, stories = set(), {}, {"asks": 0, **{k: 0 for k in KINDS.values()}}
    for line in played:
        if line["part"] == "own":
            # The ask says the words itself; the story after it is the lamp's alone.
            ask_end, story_end = line["end_ms"] + LATE_MS, line["end_ms"] + OWN_STORY_S * 1000
            for n, (ms, kind, _) in enumerate(journal):
                if n not in used and line["start_ms"] <= ms <= story_end:
                    used.add(n)
                    if ms > ask_end:
                        stories[kind] += 1
            stories["asks"] += 1
            continue
        key = "%s %s%s" % (line["part"], line["word"], " far" if line["far"] else "")
        part = parts.setdefault(key, {"played": 0, "heard": 0, "taken_as_own": 0, "no_speech": 0,
                                      "at_bar": {str(b): 0 for b in BARS}})
        part["played"] += 1
        hits = [n for n, (ms, _, _) in enumerate(journal)
                if n not in used and line["start_ms"] <= ms <= line["end_ms"] + LATE_MS]
        used.update(hits)
        kinds = {journal[n][1] for n in hits}
        part["heard"] += "heard" in kinds
        if sounds is not None:
            was = part.setdefault("lamp_was", {}).setdefault(lamp_was(sounds, line["start_ms"]), {"played": 0, "heard": 0})
            was["played"] += 1
            was["heard"] += "heard" in kinds
        part["taken_as_own"] += "own" in kinds and "heard" not in kinds
        part["no_speech"] += "no_speech" in kinds and not kinds & {"heard", "own"}
        best = max((journal[n][2] for n in hits), default=0.0)
        for bar in BARS:
            part["at_bar"][str(bar)] += best >= bar
    rest = [row for n, row in enumerate(journal) if n not in used]
    out = {"parts": parts, "own_stories": stories,
           "outside_any_line": {k: sum(kind == k for _, kind, _ in rest) for k in KINDS.values()}}
    if recording is not None:
        out["stop_words_the_lamp_said"] = said
    return out


def main(argv=None):
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = p.add_subparsers(dest="cmd", required=True)
    sub.add_parser("list")
    t = sub.add_parser("play")
    t.add_argument("part", choices=("over", "quiet", "others", "own", "named", "bare"))
    t.add_argument("log")
    t.add_argument("--first", type=int, default=1, help="the part's line to start from, 1 = the first")
    t.add_argument("--lines", type=int, help="how many to play (default: to the part's end)")
    t.add_argument("--offset-ms", type=float, default=0.0, help="the lamp's clock less this Mac's")
    c = sub.add_parser("count")
    c.add_argument("--journal", required=True)
    c.add_argument("--log")
    c.add_argument("--recording")
    args = p.parse_args(argv)
    if args.cmd == "list":
        for row in lines():
            print(json.dumps(row))
    elif args.cmd == "play":
        if args.first < 1 or (args.lines is not None and args.lines < 1):
            p.error("--first and --lines start from 1")
        rows = [r for r in lines() if r["part"] == args.part][args.first - 1:]
        with open(args.log, "a", encoding="utf-8") as log:
            play(rows[:args.lines], log, args.offset_ms, room_sound.Player())
    else:
        with open(args.journal, encoding="utf-8") as f:
            rows = f.readlines()
        journal = read_journal(rows)
        played = []
        if args.log:
            with open(args.log, encoding="utf-8") as f:
                played = [json.loads(raw) for raw in f if raw.strip()]
        if args.recording:
            with open(args.recording, encoding="utf-8", errors="replace") as f:
                out = count(journal, played, f)
        else:
            out = count(journal, played)
        out["own_words_off"] = own_offsets(rows)
        out["by_lamp"] = by_lamp(rows)
        print(json.dumps(out, indent=1))
    return 0


if __name__ == "__main__":
    sys.exit(main())
