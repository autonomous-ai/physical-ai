#!/usr/bin/env python3
"""The wake trial's go or no-go (the PM's (c) on #11876, 21 Dec): a name model swapped in for the
installed one on a test lamp while the live test plays its calls. Run on the Mac beside the lamp.

    wake_day.py --lamp lamp-XXXX --live OUT [--live OUT2 ...] --from WHEN --to WHEN [--json]

--live: the live test's output folders (`bench.py live --out OUT`); each pass's live-N.json keeps
the calls it played, on the lamp's clock. --from and --to: the window, as Unix seconds or ISO 8601
with its offset (2026-12-21T15:00+07:00). Run it once for the candidate's hours and once for the
installed model's, to compare them.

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

HERE = os.path.dirname(os.path.abspath(__file__))
SIDE = os.path.join(HERE, "wake_side.py")
HEARD_AT_LEAST, FALSE_A_DAY_AT_MOST = 0.95, 1.0
DAY_H = 24.0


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


def verdict(c):
    """The numbers the PM asked for, and go, no-go or not yet."""
    hours = (c["to_ms"] - c["from_ms"]) / 3.6e6
    n, k = c["played_calls"], c["played_heard"]
    false = c["wakes_by"]["false"]
    a_day = false / hours * DAY_H if hours > 0 else None
    out = {
        "hours": round(hours, 2), "calls_played": n, "calls_heard": k,
        "heard_share": round(k / n, 3) if n else None, "heard_share_95_low": round(wilson_low(k, n), 3) if n else None,
        "false_wakes": false, "false_a_day": round(a_day, 2) if a_day is not None else None,
        "false_a_day_95_high": round(poisson_high(false) / hours * DAY_H, 2) if hours > 0 else None,
        "person_calls_heard": c["wakes_by"]["person"],
    }
    reasons = []
    if n and k / n < HEARD_AT_LEAST:
        reasons.append("heard %d of %d, under %d%%" % (k, n, HEARD_AT_LEAST * 100))
    # Inside a day, more than the day's allowance is already too many; over longer, the rate decides.
    if (hours <= DAY_H and false > FALSE_A_DAY_AT_MOST) or (hours > DAY_H and a_day > FALSE_A_DAY_AT_MOST):
        reasons.append("%d false wakes in %.1f h, %.1f a day" % (false, hours, a_day))
    if reasons:
        out["verdict"] = "no-go: " + "; ".join(reasons)
    elif not n or hours < DAY_H:
        out["verdict"] = "not yet: %s" % ("no call was played" if not n else "%.1f h of %d" % (hours, DAY_H))
    else:
        out["verdict"] = "go"
    if not c["shadow_lines"] and c["wakes"] > c["wakes_by"]["played"]:
        out["warning"] = ("no name-words shadow line in the window, so every wake outside a played call counts as "
                          "false: set PAI_NAME_WORDS_SHADOW=on for pai-voice to tell a person's call")
    if c["pai_name_starts"]:
        out["warning_restarts"] = ("pai-name started %d time(s) in the window: if the model changed, split the window "
                                   "at the swap" % c["pai_name_starts"])
    return out


def table(c, v):
    rows = [
        "Wake trial, %s to %s (%.1f h), model %s" % (
            datetime.datetime.fromtimestamp(c["from_ms"] / 1000).isoformat(timespec="minutes"),
            datetime.datetime.fromtimestamp(c["to_ms"] / 1000).isoformat(timespec="minutes"),
            v["hours"], (c.get("model_sha256_now") or "unknown")[:16]),
        "",
        "| | count |",
        "|---|---|",
        "| calls played (live test) | %d |" % v["calls_played"],
        "| heard at pai-name's bar | %d (%s, 95%% low %s) |" % (v["calls_heard"], v["heard_share"], v["heard_share_95_low"]),
        "| missed, by best near score | %s |" % ", ".join("%s: %d" % kv for kv in c["played_missed_near"].items()),
        "| wakes in all | %d |" % c["wakes"],
        "| on a played call / a person's call | %d / %d |" % (c["wakes_by"]["played"], c["wakes_by"]["person"]),
        "| false wakes | %d (%s a day, 95%% high %s) |" % (v["false_wakes"], v["false_a_day"], v["false_a_day_95_high"]),
        "| false, by how the line began | %s |" % (", ".join("%s: %d" % kv for kv in sorted(c["false_by_began"].items())) or "none"),
        "",
        "**%s**" % v["verdict"],
    ]
    for key in ("warning", "warning_restarts"):
        if v.get(key):
            rows.append("- " + v[key])
    return "\n".join(rows)


def main(argv=None):
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--lamp", required=True)
    p.add_argument("--ssh", help="the ssh command to the lamp (default: ssh -o BatchMode=yes orangepi@LAMP.local)")
    p.add_argument("--live", action="append", required=True, help="a live test's output folder (repeatable)")
    p.add_argument("--from", dest="from_", required=True)
    p.add_argument("--to", required=True)
    p.add_argument("--json", action="store_true")
    args = p.parse_args(argv)
    try:
        from_ms, to_ms = when(args.from_), when(args.to)
    except ValueError as e:
        p.error(str(e))
    if to_ms <= from_ms:
        p.error("--to must come after --from")
    played = played_calls(args.live, from_ms, to_ms)
    ssh = shlex.split(args.ssh or "ssh -o BatchMode=yes -o ConnectTimeout=15 orangepi@%s.local" % args.lamp)
    b64 = base64.b64encode(json.dumps(played).encode()).decode()
    with open(SIDE) as f:
        code = f.read()
    r = subprocess.run(ssh + ["sudo -n python3 -I - count %d %d %s" % (from_ms, to_ms, b64)],
                       input=code, capture_output=True, text=True, timeout=900)
    if r.returncode != 0:
        print("wake_side: exit %d: %s" % (r.returncode, r.stderr.strip()[:300]), file=sys.stderr)
        return 1
    c = json.loads(r.stdout.strip().splitlines()[-1])
    v = verdict(c)
    print(json.dumps(dict(c, **v), indent=1) if args.json else table(c, v))
    return 0


if __name__ == "__main__":
    sys.exit(main())
