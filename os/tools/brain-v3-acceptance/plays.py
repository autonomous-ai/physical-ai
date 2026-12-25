#!/usr/bin/env python3
"""Plays scenes many times on one machine, one after another, and counts them.

    plays.py play SCENE[,SCENE…] TIMES OUT.jsonl [--root DIR]   plays each scene TIMES times (run-scene.py --no-build)
    plays.py count FILE.jsonl…                                  how many plays were right, for each scene

A play is right when every check of its scene passed. One that didn't happen (run-scene's exit 2) is neither right nor
wrong, and is told apart. A right play's folder is removed; another's is kept with its recording.
"""
import collections
import glob
import json
import os
import re
import shutil
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))


def told(status, printed):
    """One play as a row: how it went, the checks that failed, and its folder."""
    folder = re.search(r"folder (\S+?),", printed)
    failed = re.findall(r"^FAIL ([a-z0-9-]+): ", printed, re.M)
    went = {0: "right", 1: "wrong"}.get(status, "not played")
    if went == "wrong" and not re.search(r"^FAIL ", printed, re.M):
        went = "not played"   # it ended before a check was made
    return {"went": went, "failed": failed, "folder": folder and folder[1]}


def play(scenes, times, out, root):
    for n in range(times):
        for scene in scenes:
            run = subprocess.run([sys.executable, "-B", "-I", os.path.join(HERE, "run-scene.py"), scene, "--root", root, "--no-build"],
                                 stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, errors="replace")
            row = dict(scene=scene, **told(run.returncode, run.stdout))
            with open(out, "a") as file:
                file.write(json.dumps(row) + "\n")
            print(f"{scene} {n + 1}: {row['went']} {' '.join(row['failed'])}", flush=True)
            if row["went"] == "right":
                shutil.rmtree(row["folder"], ignore_errors=True)
            else:
                print("\n".join(line for line in run.stdout.splitlines() if line.startswith("FAIL")) or run.stdout[-1500:], flush=True)


def counted(rows):
    """For each scene, one line: right of all that were played, those not played, and which checks failed how often."""
    lines = []
    for scene in dict.fromkeys(row["scene"] for row in rows):
        mine = [row for row in rows if row["scene"] == scene]
        went = collections.Counter(row["went"] for row in mine)
        failed = collections.Counter(name for row in mine for name in set(row["failed"]))
        line = f"{scene} | {went['right']} of {went['right'] + went['wrong']}"
        if went["not played"]:
            line += f" | not played: {went['not played']}"
        if failed:
            line += " | failed: " + ", ".join(f"{name} {times}" for name, times in failed.most_common())
        lines.append(line)
    return lines


def main(argv):
    if len(argv) >= 4 and argv[0] == "play":
        root = argv[argv.index("--root") + 1] if "--root" in argv else os.path.expanduser("~/.lampsim")
        play(argv[1].split(","), int(argv[2]), argv[3], root)
        return 0
    if len(argv) >= 2 and argv[0] == "count":
        files = [name for given in argv[1:] for name in sorted(glob.glob(given, recursive=True))]
        rows = [json.loads(line) for name in files for line in open(name)]
        print("\n".join(counted(rows)) or "nothing was played")
        return 0 if rows else 1
    print(__doc__, file=sys.stderr)
    return 2


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
