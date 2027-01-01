#!/usr/bin/env python3
"""Where a spoken answer's time goes, hop by hop, from the lamp's own journal (item 4 of the PM's
03:05 on #11876): from the moment the voice decides the person's line is over to the lamp's first
sound, before and after a switch. **It reads what `pai-voice` wrote, which left on 26 December 2026: so a kept journal from before, or a lamp with an older build, and nothing a lamp of today says.**
It runs on the lamp, only reads the journal, and prints counts and times, never words:

    ssh LAMP 'sudo -n python3 -I - --split 04:30' < os/tools/brain-v3-bench/reply_hops.py

The journal turns over within the hour, so a copy of it, kept right after a test, is read the same way:

    python3 -I os/tools/brain-v3-bench/reply_hops.py --copy FILE --split 06:37

The hops, each from the end of the one before:

  words    the voice's decision that the line is over -> its words are back (pai-voice: "heard W words, the last X ms after ...")
  hand     -> the line comes to pai-mind (its line's end, less "the end E ms after it came")
  read     -> pai-mind asks its model (world, time and memory read: "model 1: asked at")
  model    -> the model's first piece, words or an act ("begun at")
  acts     -> the mind's first words: near 0 but when it acted first and was asked again ("first words")
  piece    -> the voice sends its first piece to be spoken, a clause or a few words ("piece 1: ... sent"; before
              24 Dec 2026 it also wrote "first piece to the voice", which a copy of such a journal still has)
  speech   -> the first sound of the answer ("first answer audio")

Counted: a line whose answer was asked of the mind's model and heard, with every hop in the
journal. Fixed lines and answers from elsewhere are left out, and their number is told. The voice's request and the mind's line share no id, so they are joined by
time: the first line that came to the mind from 1 s before the words to the answer's first piece.
The programs' stamps are the journal's, good to a few ms.

Not counted: the silence the voice waits out before it decides the line is over. The journal
doesn't hold it. `bench.py` times the whole wait, from the end of a played line.
"""
import argparse
import datetime
import re
import subprocess
import sys

HOPS = ("words", "hand", "read", "model", "acts", "piece", "speech")
HEARD = re.compile(r"request (\d+) heard \d+ words, the last (\d+) ms after the line ended")
PIECE = re.compile(r"request (\d+) (?:first piece to the voice|\w+ piece 1: \d+ chars, sent) (\d+) ms after the words were heard")
AUDIO = re.compile(r"request (\d+) first answer audio (\d+) ms after the words were heard(: its fixed line)?")
MIND = re.compile(r"pai-mind: line \S+: [a-z_]+; first words (\d+) ms, the end (\d+) ms after it came; "
                  r"\d+ acts; model 1: asked at (\d+) ms, begun at (\d+) ms")
GREP = r"words, the last|first piece to the voice| piece 1: |first answer audio|pai-mind: line "
EARLY_MS = 1_000      # a line may come to the mind this long before the voice's own journal line
TURN_MS = 60_000      # a request's lines come within this of its words: numbers start again at a restart
SLOW_MS = 3_000       # the bar


def turns(lines):
    """(the turns with every hop, how many answered turns lacked one), from `short-unix` lines."""
    heard, pieces, audios, minds = [], [], [], []
    for line in lines:
        head, _, rest = line.partition(" ")
        try:
            at = float(head) * 1000
        except ValueError:
            continue
        for pattern, kept in ((HEARD, heard), (PIECE, pieces), (AUDIO, audios)):
            m = pattern.search(rest)
            if m:
                kept.append((at, m.group(1), int(m.group(2)), m.groups()[2:]))
        m = MIND.search(rest)
        if m:
            first, end, asked, begun = map(int, m.groups())
            minds.append((at - end, asked, begun, first))
    minds.sort()
    taken, out, left = set(), [], 0
    for at, request, last, _ in sorted(heard):
        mine = lambda kept: next((k for k in kept if k[1] == request and at - 50 <= k[0] <= at + TURN_MS), None)
        audio, piece = mine(audios), mine(pieces)
        if not audio:
            continue                                # nothing was said
        if audio[3][0] or not piece:
            left += 1
            continue
        mind = next((i for i, m in enumerate(minds)
                     if i not in taken and at - EARLY_MS <= m[0] <= at + piece[2]), None)
        if mind is None:
            left += 1
            continue
        taken.add(mind)
        came, asked, begun, first = minds[mind]
        came -= at                                  # all from here on in ms after the words were heard
        out.append({"at": at, "words": last, "hand": came, "read": asked, "model": begun - asked,
                    "acts": first - begun, "piece": piece[2] - came - first, "speech": audio[2] - piece[2], "all": last + audio[2]})
    return out, left


def pct(values, p):
    """The p-th percentile by nearest rank."""
    v = sorted(values)
    return v[max(1, -(-len(v) * p // 100)) - 1]


def table(name, group):
    if not group:
        return ["**%s:** no answer with every hop." % name, ""]
    slow = [t for t in group if t["all"] > SLOW_MS]
    rows = ["**%s:** %d answers, %d past %d s." % (name, len(group), len(slow), SLOW_MS // 1000), "",
            "| Hop | Median | p90 | Most | Median in the slow ones |", "|---|---:|---:|---:|---:|"]
    for hop in HOPS + ("all",):
        got = [t[hop] for t in group]
        rows.append("| %s | %d | %d | %d | %s |" % (
            hop, pct(got, 50), pct(got, 90), max(got), pct([t[hop] for t in slow], 50) if slow else "-"))
    return rows + [""]


def split_ms(text, now):
    """HH:MM, today's or, if that is still to come, yesterday's, on this machine's clock."""
    hour, minute = map(int, text.split(":"))
    at = now.replace(hour=hour, minute=minute, second=0, microsecond=0)
    return (at if at <= now else at - datetime.timedelta(days=1)).timestamp() * 1000


def journal(hours):
    """The journal's lines: only those wanted where journalctl can pick them, else every line."""
    read = ["journalctl", "--since", "-%dh" % hours, "-o", "short-unix", "--no-pager"]
    got = subprocess.run(read + ["--grep", GREP], capture_output=True, text=True, errors="replace")
    if got.stdout:
        yield from got.stdout.splitlines()
        return
    with subprocess.Popen(read, stdout=subprocess.PIPE, text=True, errors="replace") as every:
        yield from every.stdout
    if every.returncode != 0:
        sys.exit("reply_hops: journalctl: exit %d" % every.returncode)


STAMP = re.compile(r"(?:\w{3} +\d+ |\d{4}-\d\d-\d\dT)(\d\d):(\d\d):(\d\d(?:\.\d+)?)\S* (.*)")


def copied(lines, now):
    """A copy's lines as `short-unix` ones: that form, or `short`, `short-precise` and `short-iso` as from the last 24 h."""
    for line in lines:
        m = STAMP.match(line)
        if not m:
            yield line
            continue
        hour, minute, second, rest = m.groups()
        at = split_ms("%s:%s" % (hour, minute), now) / 1000 + float(second)
        yield "%.6f %s" % (at, rest)


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--hours", type=int, default=26, help="how far back to read (26)")
    p.add_argument("--split", metavar="HH:MM", help="the switch: answers before and after it are told apart")
    p.add_argument("--copy", metavar="FILE", help="a copy of the journal from the last 24 h, in place of this machine's")
    a = p.parse_args()
    if a.copy:
        with open(a.copy, errors="replace") as kept:
            found, left = turns(copied(kept, datetime.datetime.now()))
    else:
        found, left = turns(journal(a.hours))
    print("Times in ms, from the voice's decision that a line is over: the silence before it isn't counted. "
          "%d more answers lack a hop (a fixed line, or not the mind's).\n" % left)
    if a.split:
        at = split_ms(a.split, datetime.datetime.now())
        print("\n".join(table("Before %s" % a.split, [t for t in found if t["at"] < at])
                        + table("After %s" % a.split, [t for t in found if t["at"] >= at])))
    else:
        print("\n".join(table("The last %d h" % a.hours, found)))


if __name__ == "__main__":
    main()
