#!/usr/bin/env python3
"""four_days.py OUTFOLDER: "said through" over the days' records, once with our own lists taken out as before and once with not_people_either.py's stricter look too. Side by side, one process a day."""
import concurrent.futures
import glob
import os
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
OUT = sys.argv[1]
H = os.path.expanduser("~")
DAYS = {
    "1229": (H + "/lamp-camera/day-1229/topics/day-1229", "t1229"),
    "1230": (H + "/lamp-camera/day-1230/raw", "t1230"),
    "1231": (H + "/lamp-sessions/lamp-rec/day-1231", "t1231"),
    "0101": (H + "/lamp-sessions/lamp-rec/day-0101", "t0101"),
}


def run(*a):
    r = subprocess.run([sys.executable, "-B", *a], capture_output=True, text=True)
    return (r.stdout + (r.stderr[-300:] if r.returncode else "")).strip().splitlines()


def topic(d, t):
    return next(p for p in (f"{d}/{t}.jsonl", f"{d}/{t}.jsonl.gz") if os.path.exists(p))


def day(k):
    d, lists = DAYS[k]
    L = sorted(p for p in glob.glob(f"{H}/lamp-camera/{lists}*") if glob.glob(p + "/cases.jsonl*"))
    a, b = f"{OUT}/before-{k}.json", f"{OUT}/strict-{k}.json"
    said = [run(HERE + "/../played_by_us.py", topic(d, "hearing_line"), a, *L)[-1]]
    said += run(HERE + "/not_people_either.py", d, a, b)
    T = [topic(d, t) for t in ("hearing_line", "hearing_turn", "call_verdict", "speaker_played", "voice_line")]
    for name, o in (("before", a), ("strict", b)):
        said += [f"{name}: {x}" for x in run(HERE + "/said_through.py", o, *T)[:3]]
    return f"== {k}, {len(L)} lists\n" + "\n".join(said)


with concurrent.futures.ThreadPoolExecutor(4) as e:
    print("\n".join(e.map(day, DAYS)))
