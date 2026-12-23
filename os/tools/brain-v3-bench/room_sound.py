#!/usr/bin/env python3
"""How one live line is played: as today, under a busy room, from across the room, or opening with a
call in a voice the name model never trained on. The PM's c7907629237 on #11876 (21 Dec): the live test plays the cases itself,
since the product owner no longer runs test sessions.

    room_sound.py try CASE "Hey Lamp, what time is it?" [--clip CLIP] [--voice Karen] [--rate 150]

plays one line as CASE on this Mac's loudspeaker (the iMac that plays the live test), and prints its
start and end, Unix ms on this Mac's clock. The live test calls `play(case, text, voice, rate, clip=None)`,
which gives the line's start and end in seconds from the call.

The cases (`CASES`):
- `plain`: the line in the `say` voice, as the live test has always played it.
- `busy`: under the line, BED_VOICES other `say` voices talking about everyday things at once, never
  the lamp's name. They start BED_LEAD_S before the line and stop BED_LEAD_S after it, each
  BED_UNDER_DB under the line, so the four together are about 10 dB under it: a conversation one desk
  away. The office is one room for sound, so a pass plays it at most once an hour (`busy_due`).
- `far`: the line rendered, then played FAR_UNDER_DB lower: a call from 2.5 m against the desk's 0.7 m,
  by the inverse square. The product owner put calls from across the room out of the wake model's
  scope on 1 Dec (name.md), so these lines are measured, not held to the 95%.
- `heldout`: a "Hey Lamp" clip from the kept set's voices that training never saw (`--clip`, or the next
  in HELDOUT_DIR in turn), then the rest of the line in the `say` voice. No person's own voice is played
  in the office (the PM's 17:12 on #12233), so its rows say "held-out voice", never "real".

Levels are set from `say`'s own output, not measured at the lamp: the pass's `room_db` says what the
lamp heard. Nothing here is a word from the lamp.
"""
import argparse
import os
import random
import re
import subprocess
import sys
import tempfile
import time

CASES = ("plain", "busy", "far", "heldout")
# The held-out voices' "Hey Lamp" clips on the Mac that plays the passes: WAV or AIFF files, played in turn.
HELDOUT_DIR = os.environ.get("PAI_HELDOUT_CALLS", os.path.expanduser("~/heldout-calls"))
BED_VOICES = ("Daniel", "Samantha", "Moira", "Rishi")
BED_UNDER_DB = 16.0  # each of four; together about 10 dB under the line
BED_LEAD_S = 1.0
FAR_UNDER_DB = 11.0  # 20 * log10(2.5 / 0.7)
# What the room talks about under a busy line: everyday office talk, never the lamp's name or a call.
BED_TALK = (
    "I think the meeting moved to Thursday afternoon, after lunch.",
    "Did you see the new coffee machine in the kitchen? It makes a decent flat white.",
    "We still need the numbers from finance before we can send the quote.",
    "My train was late again this morning, the whole line was stopped for twenty minutes.",
    "Can you share the slides with me? I want to check the second chart.",
    "The printer on the third floor is out of paper again.",
    "Let's go for noodles today, the place on the corner has a new menu.",
    "I'll call the supplier back after four, they're closed until then.",
    "Has anyone got a charger for this laptop? Mine is at home.",
    "The client liked the first draft, but they want the colours warmer.",
    "We should book the room for Friday's review before someone else does.",
    "My daughter's school has a concert next week, so I'll leave early on Tuesday.",
)
CALL = re.compile(r"^\s*hey\s+lamp\b[\s,.!?]*", re.I)


def gain(under_db):
    """afplay's volume for a sound under_db below full."""
    return round(10 ** (-under_db / 20.0), 4)


def has_name(text):
    return "lamp" in text.lower()


def after_call(text):
    """The line without its opening "Hey Lamp", for a held-out voice's clip to open."""
    m = CALL.match(text)
    if not m:
        raise ValueError("a held-out voice's line must open with Hey Lamp: %r" % text)
    return text[m.end():]


def busy_due(last_busy_ms, now_ms, every_s=3600):
    """Whether a pass may play the busy room now: not within every_s of the last one."""
    return last_busy_ms is None or now_ms - last_busy_ms >= every_s * 1000


class Player:
    """Plays on this Mac. run and popen are subprocess's, so the tests can watch the commands."""

    def __init__(self, voice="Karen", rate=150, run=subprocess.run, popen=subprocess.Popen, clock=time.time,
                 sleep=time.sleep, workdir=None, heldout_dir=None):
        self.voice, self.rate = voice, rate
        self.run, self.popen, self.clock, self.sleep = run, popen, clock, sleep
        self.workdir = workdir or tempfile.mkdtemp(prefix="room-sound-")
        self.bed = None
        self.heldout_dir, self.clips_played = heldout_dir or HELDOUT_DIR, 0

    def say(self, text, voice=None):
        self.run(["say", "-v", voice or self.voice, "-r", str(self.rate), text], check=True)

    def render(self, text, path, voice=None):
        self.run(["say", "-v", voice or self.voice, "-r", str(self.rate), "-o", path, text], check=True)
        return path

    def afplay(self, path, under_db):
        self.run(["afplay", "-v", str(gain(under_db)), path], check=True)

    def bed_files(self):
        """Each bed voice's talk, rendered once: all of BED_TALK, in its own order."""
        if self.bed is None:
            self.bed = []
            for n, voice in enumerate(BED_VOICES):
                talk = list(BED_TALK)
                random.Random(n).shuffle(talk)
                path = os.path.join(self.workdir, "bed-%s.aiff" % voice)
                if not os.path.exists(path):
                    self.render(" ".join(talk), path, voice=voice)
                self.bed.append(path)
        return self.bed

    def next_clip(self):
        """The next held-out voice's clip from heldout_dir, in name order and round again; ValueError if none."""
        found = sorted(f for f in os.listdir(self.heldout_dir)
                       if f.lower().endswith((".wav", ".aiff", ".aif"))) if os.path.isdir(self.heldout_dir) else []
        if not found:
            raise ValueError("no held-out voice's clips in %s" % self.heldout_dir)
        clip = found[self.clips_played % len(found)]
        self.clips_played += 1
        return os.path.join(self.heldout_dir, clip)

    def play(self, case, text, clip=None):
        """Play text as case; returns (start_ms, end_ms) of the line itself, on this Mac's clock."""
        if case not in CASES:
            raise ValueError("no such case: %s" % case)
        if case == "heldout" and not clip:
            clip = self.next_clip()
        if case == "plain":
            start = self.clock() * 1000
            self.say(text)
            return start, self.clock() * 1000
        if case == "far":
            path = self.render(text, os.path.join(self.workdir, "far.aiff"))
            start = self.clock() * 1000
            self.afplay(path, FAR_UNDER_DB)
            return start, self.clock() * 1000
        if case == "heldout":
            rest = after_call(text)
            start = self.clock() * 1000
            self.run(["afplay", clip], check=True)
            if rest.strip():
                self.say(rest)
            return start, self.clock() * 1000
        # busy
        beds = [self.popen(["afplay", "-v", str(gain(BED_UNDER_DB)), path]) for path in self.bed_files()]
        try:
            self.sleep(BED_LEAD_S)
            start = self.clock() * 1000
            self.say(text)
            end = self.clock() * 1000
            self.sleep(BED_LEAD_S)
        finally:
            for p in beds:
                p.terminate()
            for p in beds:
                p.wait()
        return start, end


_players = {}


def play(case, text, voice, rate, clip=None):
    """The live test's call (tests-9674, #11876): play text as case and block until all its sound is
    done. Returns (line_start_s, line_end_s), the line's own start and end in seconds from this call
    on time.monotonic, so a busy room's second before and after is outside them. A `heldout` case
    without a clip takes the next from HELDOUT_DIR, and raises ValueError when there is none. The bed is rendered once per voice and rate, on the first busy line."""
    t0 = time.monotonic()
    player = _players.get((voice, rate))
    if player is None:
        player = _players[(voice, rate)] = Player(voice, rate, clock=time.monotonic)
    start_ms, end_ms = player.play(case, text, clip)
    return start_ms / 1000.0 - t0, end_ms / 1000.0 - t0


def main(argv=None):
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = p.add_subparsers(dest="cmd", required=True)
    t = sub.add_parser("try", help="play one line as a case on this Mac")
    t.add_argument("case", choices=CASES)
    t.add_argument("text")
    t.add_argument("--clip")
    t.add_argument("--voice", default="Karen")
    t.add_argument("--rate", type=int, default=150)
    args = p.parse_args(argv)
    try:
        start, end = Player(args.voice, args.rate).play(args.case, args.text, args.clip)
    except ValueError as e:
        p.error(str(e))
    print("%s\t%d\t%d" % (args.case, start, end))
    return 0


if __name__ == "__main__":
    sys.exit(main())
