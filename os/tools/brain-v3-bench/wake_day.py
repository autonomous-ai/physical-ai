#!/usr/bin/env python3
"""The wake trial's go or no-go (the PM's (c) on #11876, 21 Dec): a name model swapped in for the
installed one on a test lamp while the live test plays its calls. Run on the Mac beside the lamp.

    wake_day.py --lamp lamp-XXXX --live OUT [--live OUT2 ...] --from WHEN [--to WHEN] [--tally FILE] [--json]

--live: the live test's output folders (`bench.py live --out OUT`); each pass's live-N.json keeps
the calls it played, on the lamp's clock. --from and --to: the window, as Unix seconds or ISO 8601
with its offset (2026-12-21T15:00+07:00); --to is at most 20 minutes before now, so a live pass still
running has saved its calls. Run it once for the candidate's hours and once for the installed model's.

A test lamp's journal is rotated by size and may hold under an hour, so a day can't be read at once:
only the hours the journal still holds are counted, and said. With --tally FILE, each run reads on
from the last window in FILE, adds its window, and judges all of them; run it every 10 minutes
(`while :; do wake_day.py ... --tally T; sleep 600; done`), one tally for each model.

wake_side.py counts on the lamp, from the journal only (pai-name's lines, and pai-voice's name-words
shadow, PAI_NAME_WORDS_SHADOW=on, to tell a person's call from a false wake). Nothing but counts,
scores, times and the running model's SHA-256 comes back, and nothing is kept on the lamp.

Targets (the PM, 21 Dec 08:10): at least 95% of calls heard, at most 1 false wake a day.
"""
import argparse
import base64
import datetime
import glob
import json
import math
import os
import shlex
import subprocess
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
SIDE = os.path.join(HERE, "wake_side.py")
HEARD_AT_LEAST, FALSE_A_DAY_AT_MOST = 0.95, 1.0
DAY_H = 24.0
# A window ends this long before now: a live pass still running has not saved its played calls yet.
LAG_MS = 20 * 60 * 1000


def when(text):
    """Unix ms from Unix seconds or ISO 8601 with an offset."""
    try:
        return int(float(text) * 1000)
    except ValueError:
        pass
    t = datetime.datetime.fromisoformat(text.replace("Z", "+00:00"))
    if t.tzinfo is None:
        raise ValueError("%s: give its offset (+07:00), or Unix seconds" % text)
    return int(t.timestamp() * 1000)


def played_calls(folders, from_ms, to_ms):
    """The calls the live test played in the window, from each pass's live-N.json, ids and times only."""
    out = []
    for folder in folders:
        for path in sorted(glob.glob(os.path.join(folder, "live-*.json"))):
            try:
                with open(path) as f:
                    result = json.load(f)
            except (OSError, ValueError):
                continue
            if result.get("void"):
                continue
            for p in result.get("played") or []:
                start, end = p.get("start_ms"), p.get("end_ms")
                if p.get("kind") == "due" or not isinstance(start, (int, float)) or not isinstance(end, (int, float)):
                    continue
                if from_ms <= start < to_ms:
                    out.append({"id": str(p.get("id", "")), "start_ms": start, "end_ms": end})
    return sorted(out, key=lambda p: p["start_ms"])


def wilson_low(k, n, z=1.96):
    """The lower end of the 95% Wilson interval of k in n."""
    if n == 0:
        return None
    p = k / n
    d = 1 + z * z / n
    return (p + z * z / (2 * n) - z * math.sqrt(p * (1 - p) / n + z * z / (4 * n * n))) / d


def poisson_high(k, alpha=0.05):
    """The 95% one-sided upper bound of a Poisson mean when k were seen."""
    def cdf(lam):
        term = total = math.exp(-lam)
        for i in range(1, k + 1):
            term *= lam / i
            total += term
        return total
    low, high = 0.0, k + 10.0 + 10 * math.sqrt(k + 1)
    for _ in range(100):
        mid = (low + high) / 2
        if cdf(mid) > alpha:
            low = mid
        else:
            high = mid
    return high


def total(windows):
    """The windows read, summed: hours seen, counts, and the models that ran."""
    t = {"windows": len(windows), "hours": 0.0, "played_calls": 0, "played_heard": 0, "wakes": 0,
         "wakes_by": {}, "false_by_began": {}, "played_missed_near": {}, "shadow_lines": 0, "pai_name_starts": 0,
         "models": [], "first_ms": None, "last_ms": None}
    for w in windows:
        t["hours"] += (w["seen_to_ms"] - w["seen_from_ms"]) / 3.6e6
        for key in ("played_calls", "played_heard", "wakes", "shadow_lines", "pai_name_starts"):
            t[key] += w[key]
        for key in ("wakes_by", "false_by_began", "played_missed_near"):
            for k, v in w[key].items():
                t[key][k] = t[key].get(k, 0) + v
        model = w.get("model_sha256_now") or "unknown"
        if model not in t["models"]:
            t["models"].append(model)
        if w["seen_to_ms"] > w["seen_from_ms"]:
            t["first_ms"] = min(t["first_ms"] or w["seen_from_ms"], w["seen_from_ms"])
            t["last_ms"] = max(t["last_ms"] or w["seen_to_ms"], w["seen_to_ms"])
    return t


def verdict(t):
    """The numbers the PM asked for over the hours the journal let us see, and go, no-go or not yet."""
    hours = t["hours"]
    n, k = t["played_calls"], t["played_heard"]
    false = t["wakes_by"].get("false", 0)
    a_day = false / hours * DAY_H if hours > 0 else None
    out = {
        "hours_seen": round(hours, 2), "calls_played": n, "calls_heard": k,
        "heard_share": round(k / n, 3) if n else None, "heard_share_95_low": round(wilson_low(k, n), 3) if n else None,
        "false_wakes": false, "false_a_day": round(a_day, 2) if a_day is not None else None,
        "false_a_day_95_high": round(poisson_high(false) / hours * DAY_H, 2) if hours > 0 else None,
        "person_calls_heard": t["wakes_by"].get("person", 0), "name_refused": t["wakes_by"].get("refused", 0),
    }
    reasons = []
    if n and k / n < HEARD_AT_LEAST:
        reasons.append("heard %d of %d, under %d%%" % (k, n, HEARD_AT_LEAST * 100))
    # Inside a day, more than the day's allowance is already too many; over longer, the rate decides.
    if (hours <= DAY_H and false > FALSE_A_DAY_AT_MOST) or (hours > DAY_H and a_day > FALSE_A_DAY_AT_MOST):
        reasons.append("%d false wakes in %.1f h seen, %.1f a day" % (false, hours, a_day))
    if reasons:
        out["verdict"] = "no-go: " + "; ".join(reasons)
    elif not n or hours < DAY_H:
        out["verdict"] = "not yet: %s" % ("no call was played" if not n else "%.1f h seen of %d" % (hours, DAY_H))
    else:
        out["verdict"] = "go"
    warnings = []
    if not t["shadow_lines"] and t["wakes"] > t["wakes_by"].get("played", 0):
        warnings.append("no name-words shadow line, so every wake outside a played call counts as false: set "
                        "PAI_NAME_WORDS_SHADOW=on for pai-voice to tell a person's call")
    if len(t["models"]) > 1:
        warnings.append("more than one model ran (%s): keep each model's windows in its own tally"
                        % ", ".join(m[:16] for m in t["models"]))
    if t["pai_name_starts"]:
        warnings.append("pai-name started %d time(s): if the model changed, split at the swap" % t["pai_name_starts"])
    if t["first_ms"] is not None:
        span = (t["last_ms"] - t["first_ms"]) / 3.6e6
        if span - hours > 0.1:
            warnings.append("%.1f h between %s and %s were not seen (the journal had rotated past them): read "
                            "more often" % (span - hours, stamp(t["first_ms"]), stamp(t["last_ms"])))
    out["warnings"] = warnings
    return out


def stamp(ms):
    return datetime.datetime.fromtimestamp(ms / 1000).isoformat(timespec="minutes")


def table(t, v):
    by = t["wakes_by"]
    rows = [
        "Wake trial, %s to %s: %.1f h seen in %d read(s), model %s" % (
            stamp(t["first_ms"]) if t["first_ms"] else "-", stamp(t["last_ms"]) if t["last_ms"] else "-",
            v["hours_seen"], t["windows"], ", ".join(m[:16] for m in t["models"]) or "unknown"),
        "",
        "| | count |",
        "|---|---|",
        "| calls played (live test) | %d |" % v["calls_played"],
        "| heard at pai-name's bar | %d (%s, 95%% low %s) |" % (v["calls_heard"], v["heard_share"], v["heard_share_95_low"]),
        "| missed, by best near score | %s |" % (", ".join("%s: %d" % kv for kv in t["played_missed_near"].items()) or "none"),
        "| wakes in all | %d |" % t["wakes"],
        "| on a played call / a person's call / the name refused (OK Lamp) | %d / %d / %d |" % (
            by.get("played", 0), by.get("person", 0), by.get("refused", 0)),
        "| false wakes | %d (%s a day, 95%% high %s) |" % (v["false_wakes"], v["false_a_day"], v["false_a_day_95_high"]),
        "| false, by how the line began | %s |" % (", ".join("%s: %d" % kv for kv in sorted(t["false_by_began"].items())) or "none"),
        "",
        "**%s**" % v["verdict"],
    ]
    rows += ["- " + w for w in v["warnings"]]
    return "\n".join(rows)


def read_tally(path):
    """The windows already read, one JSON line each."""
    try:
        with open(path) as f:
            return [json.loads(line) for line in f if line.strip()]
    except FileNotFoundError:
        return []


def read_lamp(args, from_ms, to_ms):
    """One window's counts from the lamp, for the calls the live test saved in it."""
    played = played_calls(args.live, from_ms, to_ms)
    ssh = shlex.split(args.ssh or "ssh -o BatchMode=yes -o ConnectTimeout=15 orangepi@%s.local" % args.lamp)
    b64 = base64.b64encode(json.dumps(played).encode()).decode()
    with open(SIDE) as f:
        code = f.read()
    r = subprocess.run(ssh + ["sudo -n python3 -I - count %d %d %s" % (from_ms, to_ms, b64)],
                       input=code, capture_output=True, text=True, timeout=900)
    if r.returncode != 0:
        raise RuntimeError("wake_side: exit %d: %s" % (r.returncode, r.stderr.strip()[:300]))
    return json.loads(r.stdout.strip().splitlines()[-1])


def main(argv=None, now_ms=None, read=read_lamp):
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--lamp", required=True)
    p.add_argument("--ssh", help="the ssh command to the lamp (default: ssh -o BatchMode=yes orangepi@LAMP.local)")
    p.add_argument("--live", action="append", required=True, help="a live test's output folder (repeatable)")
    p.add_argument("--from", dest="from_", required=True)
    p.add_argument("--to", help="the window's end (default: now, less the lag)")
    p.add_argument("--tally", help="a file of the windows read so far: read on from the last, and judge them all")
    p.add_argument("--json", action="store_true")
    args = p.parse_args(argv)
    now_ms = now_ms if now_ms is not None else int(time.time() * 1000)
    try:
        from_ms = when(args.from_)
        to_ms = min(when(args.to), now_ms - LAG_MS) if args.to else now_ms - LAG_MS
    except ValueError as e:
        p.error(str(e))
    windows = read_tally(args.tally) if args.tally else []
    if windows:
        from_ms = max(from_ms, max(w["seen_to_ms"] for w in windows))
    if to_ms > from_ms:
        try:
            w = read(args, from_ms, to_ms)
        except (RuntimeError, OSError, ValueError, subprocess.SubprocessError) as e:
            print(str(e), file=sys.stderr)
            return 1
        if w["seen_to_ms"] > w["seen_from_ms"]:
            windows.append(w)
            if args.tally:
                with open(args.tally, "a") as f:
                    f.write(json.dumps(w) + "\n")
    t = total(windows)
    v = verdict(t)
    print(json.dumps(dict(t, **v), indent=1) if args.json else table(t, v))
    return 0


if __name__ == "__main__":
    sys.exit(main())
