#!/usr/bin/env python3
"""The PM's seven scenes (18:56) as a table, from one run of the scenes workflow on a build.

    gh run view RUN --log > run.log
    python3 -B -I build-table.py run.log

Reads only the lines `run-scene` prints ("NAME: N PASS, M FAIL, K WARN" and the FAIL lines that follow a scene's folder),
never a recording. Each of the seven rows lists the virtual-lamp scenes that stand for it; a row with no scene says so.
The scores at 10:00 come from the main test lamp; this table says what the virtual lamp shows of the same build."""

import re
import sys

ROWS = (
    ("1. Alone: rests and glances, never twitches or talks to nobody", ("first-rest", "thought-step", "thought-nonstop", "thought-looks-alone")),
    ("2. Someone quiet at the desk: starts something itself, once", ("first-arrival", "first-arrival-awake", "first-look", "thought-saw")),
    ("3. Conversation: under 3 s, no Hey Lamp for follow-ups, no repeats", ("first-hey", "thought-hey", "thought-talk", "thought-reply",
                                                                           "thought-reply-over", "first-unnamed", "thought-said", "thought-gave-way", "thought-waited")),
    ("4. Two people talking to each other: a glance, no butting in", ("first-two-talking",)),
    ("5. It moves on its own, and the move fits", ("thought-curious", "thought-laugh", "first-joke", "thought-look-stays", "thought-lets-go", "thought-lets-go-risen", "thought-finds-thing", "thought-acts-first", "thought-theirs-first", "thought-knock", "thought-feelings", "thought-feeling-acts", "thought-v1-moves", "thought-skill", "thought-skill-asked", "thought-skill-twice",
                                                   "act-turns", "act-rank")),
    ("6. Stop and wait: quiet within 1 s", ("first-stop", "first-stop-word", "first-pause", "first-hold-silent", "first-hold-wait",
                                             "first-hold-stop", "first-hold-new-wish", "act-dance-wait", "go-on-after-wait")),
    ("7. A long chat: stays on topic and remembers", ("thought-summary", "thought-note", "thought-mood", "thought-learned")),
)

COUNTS = re.compile(r"run-scene: ([a-z0-9-]+): (\d+) PASS, (\d+) FAIL, (\d+) WARN")
FOLDER = re.compile(r"run-scene: ([a-z0-9-]+): folder ")
FAILED = re.compile(r"run-scene: FAILED: (.*)")
CUT_OFF = "didn't finish"   # started, and its counts never came: the job was cut or cancelled in it
FAIL = re.compile(r"\bFAIL ([a-z0-9-]+): (.*)")


def read(path):
    """{scene: (passed, failed, [fail names], why it says nothing, or None)}: a scene with a folder and no counts was cut off."""
    found, scene = {}, None
    with open(path, errors="replace") as log:
        for line in log:
            if m := FOLDER.search(line):
                scene = m.group(1)
                found[scene] = [0, 0, [], CUT_OFF]
            elif scene and (m := FAILED.search(line)):
                found[scene][3] = m.group(1)[:80]
            elif m := COUNTS.search(line):
                row = found.setdefault(m.group(1), [0, 0, [], None])
                row[0], row[1], row[3] = int(m.group(2)), int(m.group(3)), None
                scene = None
            elif scene and (m := FAIL.search(line)) and m.group(1) not in found[scene][2]:
                found[scene][2].append(m.group(1))
    return found


def main(argv):
    if len(argv) != 1:
        print(__doc__.strip().splitlines()[0], file=sys.stderr)
        return 2
    found = read(argv[0])
    if not any(row[1] or row[0] for row in found.values()):
        # The job allows failures, so a build that didn't compile still ends green (run 51362180906): never a table of blanks.
        why = next((row[3] for row in found.values() if row[3]), "no scene in the log")
        print(f"NO SCENE PLAYED: {why}. The run's own green says nothing here.")
        return 1
    print("| row | scenes clean | what failed |")
    print("|---|---|---|")
    for title, scenes in ROWS:
        ran = [s for s in scenes if s in found]
        clean = [s for s in ran if found[s][1] == 0 and found[s][3] is None]
        bad = []
        for s in ran:
            passed, failed, names, why = found[s]
            if why:
                bad.append(f"`{s}` " + (CUT_OFF if why == CUT_OFF else "didn't play"))
            elif failed:
                bad.append(f"`{s}` {', '.join(names[:3]) or str(failed) + ' failed'}")
        missing = [s for s in scenes if s not in found]
        print(f"| {title} | {len(clean)} of {len(ran)}" + (f" ({len(missing)} not run)" if missing else "") + " | "
              + ("; ".join(bad) if bad else "—" if ran else "no scene ran") + " |")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
