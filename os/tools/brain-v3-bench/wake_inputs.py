#!/usr/bin/env python3
"""Candidate 3's inputs from the recording day's windows: brought from the lamp into the wake data folder,
each joined to the live test's lines, and sorted into the lists Hear 2 trains from. The PM's 19:04 on #12233
(21 Dec): bench calls labelled apart from people's, root-only on both ends, nothing to any shared place.

    wake_inputs.py --live LIVE_OUT [--live ...] (--windows DIR | --lamp-ssh SSH --remote-dir DIR)
                   (--dest WAKE_DATA_DIR | --dry-run)

--windows: a folder wake_windows.py wrote (windows.tsv and w-*.wav, and the room's sound kept whole:
  starts.tsv and part-*.wav, the wake gate's office hours), already on this machine. All of them are copied.
--lamp-ssh, --remote-dir: the same folder on the lamp. SSH is a command that runs its last argument there
  (as the live test's --ssh). It's read with `sudo -n`: windows.tsv alone for --dry-run, else a tar of the
  folder, unpacked straight into --dest.
--live: the live test's output folders (live.tsv and live-N.json), to tell its calls apart. --live-tz: the
  UTC offset live.tsv's start times were written in (default: this machine's).
--dest: the wake data folder. It's made 0700, must be this user's and not writable by others, and the lists
  are written into it at 0600: positives.tsv, negatives.tsv and unsure.tsv.
--dry-run: reads windows.tsv only and prints the counts. Nothing is copied or written.

Each window is:
- `bench`: it began within a line the live test played (with play times, #12142), or its line's request is
  one of a pass's lines and it began in that pass (from the pass's start to PASS_S after). Every bench line opens with "Hey Lamp", so all of its windows are positives, whatever the
  voice did; the ones it didn't call are the misses the bench shows.
- `in_pass`: in a pass with no play times, a line numbered between the pass's own, or a hearing no line
  followed: the bench's sound the voice made no line of, or a person's. Unsure. With play times, only the
  played spans are the bench's.
- `person`: anything else. `called` is a positive; `not_called`, `no_words` and `no_line` are negatives,
  except a `not_called` or `no_line` window followed within RETRY_S by a person's `called` one: the second try
  of a call the lamp missed (as at 15:46 on 21 Dec), unsure, for Hear 2 to listen to.
A window's label comes from the voice's line, and the voice also calls on a tap or a computer's turn: a
person's `called` window can be one of those, rarely. Times are the lamp's clock; live.tsv's are the Mac's,
seconds apart.
"""
import argparse
import datetime
import glob
import json
import os
import stat
import subprocess
import sys
import tarfile
import io
import shlex
import shutil

PASS_S = 15 * 60
LEAD_MS = 1000  # a played line's call can begin a little before the play's start is stamped
RETRY_S = 30
LISTS = ("positives", "negatives", "unsure")
HEAD = ("file", "began_ms", "kind", "score", "label", "source", "why")


def read_windows(text):
    """windows.tsv's rows as dicts."""
    lines = [l for l in text.splitlines() if l.strip()]
    if not lines:
        return []
    head = lines[0].split("\t")
    out = []
    for l in lines[1:]:
        cells = l.split("\t")
        if len(cells) != len(head):
            continue
        w = dict(zip(head, cells))
        w["began_ms"] = int(w["began_ms"])
        w["request"] = int(w["request"]) if w.get("request") else None
        out.append(w)
    return out


def passes(folders, tz=None):
    """[(start_ms, pass number, {request, ...}, [(played start_ms, end_ms), ...])] of the live test's passes that
    played lines. A bench from before #12142 keeps no play times: its list is empty."""
    out = []
    for folder in folders:
        starts = {}
        path = os.path.join(folder, "live.tsv")
        if os.path.exists(path):
            for line in open(path).read().splitlines()[1:]:
                cells = line.split("\t")
                if len(cells) > 2 and cells[1].isdigit():
                    t = datetime.datetime.strptime(cells[0], "%Y-%m-%d %H:%M:%S")
                    if tz is not None:
                        t = t.replace(tzinfo=tz)
                    starts[int(cells[1])] = t.timestamp() * 1000
        for f in glob.glob(os.path.join(folder, "live-*.json")):
            n = os.path.basename(f)[5:-5]
            if not n.isdigit() or int(n) not in starts:
                continue
            try:
                d = json.load(open(f))
            except ValueError:
                continue
            requests = {l["request"] for l in d.get("lines") or [] if l.get("request") is not None}
            played = [(x["start_ms"], x["end_ms"]) for x in d.get("played") or [] if "start_ms" in x and "end_ms" in x]
            if requests or played:
                out.append((starts[int(n)], int(n), requests, played))
    return sorted(out)


def sort(windows, live):
    """Each window with its source, list and why."""
    out = []
    for w in sorted(windows, key=lambda w: w["began_ms"]):
        began, req = w["began_ms"], w["request"]
        inside = [p for p in live if p[0] <= began <= p[0] + PASS_S * 1000]
        timed = [p for p in inside if p[3]]
        if any(a - LEAD_MS <= began <= b for p in timed for a, b in p[3]) or any(req in p[2] for p in inside):
            src, lst, why = "bench", "positives", "a bench line, which opens with Hey Lamp"
        elif any(not p[3] and (req is None or min(p[2]) <= req <= max(p[2])) for p in inside if p[2]):
            # A pass with no play times: a line between its own, or a hearing no line followed, may be its sound.
            src, lst, why = "in_pass", "unsure", "in a live pass, not one of its lines"
        elif w["label"] == "called":
            src, lst, why = "person", "positives", "the voice called it"
        else:
            src, lst, why = "person", "negatives", "the voice didn't call it (%s)" % w["label"]
        out.append(dict(w, source=src, list=lst, why=why))
    for i, w in enumerate(out):
        if w["source"] == "person" and w["label"] in ("not_called", "no_line"):
            later = [x for x in out[i + 1:] if x["began_ms"] - w["began_ms"] <= RETRY_S * 1000]
            if any(x["source"] == "person" and x["label"] == "called" for x in later):
                w.update(list="unsure", why="a second try came within %d s: likely a missed call" % RETRY_S)
    return out


def counts(sorted_windows):
    c = {}
    for w in sorted_windows:
        key = "%s %s %s" % (w["list"], w["source"], w["label"])
        c[key] = c.get(key, 0) + 1
    near = sum(1 for w in sorted_windows if w["list"] == "positives" and w["kind"] == "near")
    return {"windows": len(sorted_windows), "by_list_source_label": dict(sorted(c.items())),
            "positives_only_near_the_bar": near,
            "lists": {l: sum(1 for w in sorted_windows if w["list"] == l) for l in LISTS}}


def dest_dir(path):
    os.makedirs(path, mode=0o700, exist_ok=True)
    st = os.stat(path)
    if st.st_uid != os.geteuid() or st.st_mode & (stat.S_IWGRP | stat.S_IWOTH):
        raise SystemExit("wake_inputs: %s must be this user's own and not writable by others" % path)
    os.chmod(path, 0o700)
    return path


def write_lists(dest, sorted_windows):
    for name in LISTS:
        fd = os.open(os.path.join(dest, name + ".tsv"), os.O_WRONLY | os.O_CREAT | os.O_TRUNC | getattr(os, "O_NOFOLLOW", 0), 0o600)
        with os.fdopen(fd, "w") as f:
            f.write("\t".join(HEAD) + "\n")
            for w in sorted_windows:
                if w["list"] == name:
                    f.write("\t".join(str(w[k]) for k in HEAD) + "\n")


def kept(name):
    """The files the recorder keeps: the windows and their list, and the room's parts and theirs."""
    return name in ("windows.tsv", "starts.tsv") or (name.endswith(".wav") and name.startswith(("w-", "part-")))


def unpack(data, dest):
    """A tar of the lamp's folder into dest, read as a stream (bytes, or a file such as a pipe): only the
    recorder's own files (kept()), never a link or a path."""
    stream = io.BytesIO(data) if isinstance(data, bytes) else data
    with tarfile.open(fileobj=stream, mode="r|*") as tar:
        for m in tar:
            name = os.path.basename(m.name)
            if not m.isfile() or m.name not in (name, "./" + name) or not kept(name):
                continue
            fd = os.open(os.path.join(dest, name), os.O_WRONLY | os.O_CREAT | os.O_TRUNC | getattr(os, "O_NOFOLLOW", 0), 0o600)
            with os.fdopen(fd, "wb") as f:
                shutil.copyfileobj(tar.extractfile(m), f)


def main(argv=None):
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--live", action="append", default=[])
    p.add_argument("--live-tz", help="live.tsv's UTC offset, e.g. +07:00")
    src = p.add_mutually_exclusive_group(required=True)
    src.add_argument("--windows")
    src.add_argument("--lamp-ssh")
    p.add_argument("--remote-dir", default="/var/lib/pai-wake-windows")
    out = p.add_mutually_exclusive_group(required=True)
    out.add_argument("--dest")
    out.add_argument("--dry-run", action="store_true")
    args = p.parse_args(argv)
    os.umask(0o077)
    tz = None
    if args.live_tz:
        sign = -1 if args.live_tz.startswith("-") else 1
        h, m = args.live_tz.lstrip("+-").split(":")
        tz = datetime.timezone(sign * datetime.timedelta(hours=int(h), minutes=int(m)))
    dest = None if args.dry_run else dest_dir(args.dest)
    if args.windows:
        text = open(os.path.join(args.windows, "windows.tsv")).read()
        if dest:
            for name in os.listdir(args.windows):
                if kept(name):
                    with open(os.path.join(args.windows, name), "rb") as a:
                        fd = os.open(os.path.join(dest, name), os.O_WRONLY | os.O_CREAT | os.O_TRUNC | getattr(os, "O_NOFOLLOW", 0), 0o600)
                        with os.fdopen(fd, "wb") as b:
                            shutil.copyfileobj(a, b)
    elif args.dry_run:
        text = subprocess.run([args.lamp_ssh, "sudo -n cat %s" % shlex.quote(args.remote_dir + "/windows.tsv")],
                              capture_output=True, text=True, check=True, timeout=120).stdout
    else:
        # Streamed, so the night's windows are never all in memory (Reviewers 1 and 4 on #12246).
        inner = "cd %s && tar -cf - windows.tsv $(ls | grep -E '^(w|part)-.*\\.wav$|^starts\\.tsv$')" % shlex.quote(args.remote_dir)
        proc = subprocess.Popen([args.lamp_ssh, "sudo -n sh -c %s" % shlex.quote(inner)], stdout=subprocess.PIPE)
        try:
            unpack(proc.stdout, dest)
        finally:
            proc.stdout.close()
            if proc.wait(timeout=1800):
                raise SystemExit("wake_inputs: the copy from the lamp failed (exit %d)" % proc.returncode)
        text = open(os.path.join(dest, "windows.tsv")).read()
    found = sort(read_windows(text), passes(args.live, tz))
    if dest:
        write_lists(dest, found)
    print(json.dumps(counts(found), indent=1))
    return 0


if __name__ == "__main__":
    sys.exit(main())
