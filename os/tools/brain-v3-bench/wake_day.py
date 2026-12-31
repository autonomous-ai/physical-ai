#!/usr/bin/env python3
"""The wake trial's go or no-go (the PM's (c) on #11876, 21 Dec): a name model swapped in for the
installed one on a test lamp while the live test plays its calls. Run on the Mac beside the lamp,
every 5 minutes, one tally file for each model:

    while :; do wake_day.py --lamp lamp-XXXX --live OUT --from WHEN --tally installed.jsonl; sleep 300; done

--live: the live test's output folders (`bench.py live --out OUT`); each pass's live-N.json keeps
the calls it played, on the lamp's clock. --from (and --to): the trial's hours for this model, as
Unix seconds or ISO 8601 with its offset (2026-12-21T15:00+07:00).

A test lamp's journal is rotated by size and holds well under an hour of pai-name's and pai-voice's
rows, so reading and judging are apart. Each run:
- reads: wake_side.py on the lamp returns the hearings, shadow classes and pai-name starts logged
  since the last read (times, scores and classes only), and when the two units' rows begin; they are
  added to the tally. A read whose units begin after the last read leaves a gap, which is said.
- judges: each span the reads cover, up to a minute before the last read (a wake's shadow line is
  written by then) and up to the newest saved live pass (a pass still running hasn't saved its
  calls). Only the hours judged are counted, and they are said.
--no-read judges the tally without reaching the lamp.

The voice's name-words shadow (PAI_NAME_WORDS_SHADOW=on) tells a person's call from a false wake.

Targets (the PM, 21 Dec 08:10): at least 95% of calls heard, at most 1 false wake a day.
"""
import argparse
import datetime
import glob
import json
import math
import os
import importlib.util
import shlex
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
SIDE = os.path.join(HERE, "wake_side.py")
_spec = importlib.util.spec_from_file_location("wake_side", SIDE)
side = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(side)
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


def total(windows):
    """The windows read, summed: hours seen, counts, and the models that ran."""
    t = {"windows": len(windows), "hours": 0.0, "played_calls": 0, "played_heard": 0, "wakes": 0,
         "wakes_by": {}, "false_by_began": {}, "played_missed_near": {}, "shadow_lines": 0, "pai_name_starts": 0,
         "models": [], "first_ms": None, "last_ms": None, "void_hours": 0.0}
    for w in windows:
        t["hours"] += (w["seen_to_ms"] - w["seen_from_ms"]) / 3.6e6
        t["void_hours"] += w.get("void_ms", 0) / 3.6e6
        for key in ("played_calls", "played_heard", "wakes", "shadow_lines", "pai_name_starts"):
            t[key] += w[key]
        for key in ("wakes_by", "false_by_began", "played_missed_near"):
            for k, v in w[key].items():
                t[key][k] = t[key].get(k, 0) + v
        for model in w.get("models") or [w.get("model_sha256_now") or "unknown"]:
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
        if t["void_hours"] > 0:
            warnings.append("%.1f h of voided live passes were left out" % t["void_hours"])
        if span - hours - t["void_hours"] > 0.1:
            warnings.append("%.1f h between %s and %s were not seen (the journal had rotated past them): read "
                            "more often" % (span - hours - t["void_hours"], stamp(t["first_ms"]), stamp(t["last_ms"])))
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
    """The reads so far, one JSON line each."""
    try:
        with open(path) as f:
            return [json.loads(line) for line in f if line.strip()]
    except FileNotFoundError:
        return []


def saved_until_ms(folders):
    """When the live test last saved a pass (live.tsv or a live-N.json), by this Mac's clock: a call
    played before it is in a saved pass."""
    times = []
    for folder in folders:
        for path in [os.path.join(folder, "live.tsv")] + glob.glob(os.path.join(folder, "live-*.json")):
            try:
                times.append(os.path.getmtime(path) * 1000)
            except OSError:
                pass
    return int(max(times)) if times else None


def spans(reads):
    """The stretches the reads cover with no gap, as [from, to, models]: a read covers from where it
    asked (or, when the journal had rotated past that, from where the units' rows begin) to its read."""
    out = []
    for r in sorted(reads, key=lambda r: r["read_ms"]):
        begin = max(r["from_ms"], r.get("units_from_ms") or r["from_ms"])
        model = r.get("model_sha256_now") or "unknown"
        if out and begin <= out[-1][1]:
            out[-1][1] = max(out[-1][1], r["read_ms"])
            if model not in out[-1][2]:
                out[-1][2].append(model)
        elif r["read_ms"] > begin:
            out.append([begin, r["read_ms"], [model]])
    return out


def void_spans(folders):
    """The spans of live passes whose calls aren't known, from the start in live.tsv (this Mac's local
    time) to when their live-N.json was written, so their time is left out: a pass that voided (after
    it began playing it kept no `played`), and a pass with no `played` at all (a live test run from a
    bench.py before #12142, which kept no play times)."""
    out = []
    for folder in folders:
        try:
            with open(os.path.join(folder, "live.tsv")) as f:
                rows = [line.rstrip("\n").split("\t") for line in f]
        except OSError:
            continue
        for row in rows:
            if len(row) < 2 or not row[1].isdigit():
                continue
            path = os.path.join(folder, "live-%s.json" % row[1])
            try:
                with open(path) as f:
                    result = json.load(f)
                voided = bool(result.get("void")) or "played" not in result
                end = os.path.getmtime(path) * 1000
                begin = datetime.datetime.strptime(row[0], "%Y-%m-%d %H:%M:%S").timestamp() * 1000
            except (OSError, ValueError):
                continue
            if voided and end > begin:
                out.append((int(begin), int(end)))
    return sorted(out)


def without(a, b, holes):
    """[a, b) less the holes, as pieces."""
    pieces = []
    for ha, hb in holes:
        if hb <= a or ha >= b:
            continue
        if ha > a:
            pieces.append((a, ha))
        a = max(a, hb)
    if b > a:
        pieces.append((a, b))
    return pieces


def judge(reads, folders, from_ms, to_ms, saved_ms, voids=None):
    """The windows judged: each covered span, from --from to --to, ending a minute before its last
    read and at the newest saved pass."""
    ev = side.merge(reads)
    windows = []
    for begin, end, models in spans(reads):
        a = max(begin, from_ms)
        b = min(end - side.SHADOW_WITHIN_MS, to_ms)
        if saved_ms is not None:
            b = min(b, saved_ms)
        else:
            b = a  # no pass saved: no call can be counted yet
        if b <= a:
            continue
        pieces = without(a, b, void_spans(folders) if voids is None else voids)
        for x, y in pieces:
            w = side.count(ev, x, y, played_calls(folders, x, y))
            w["models"] = list(models)
            windows.append(w)
        left_out = (b - a) - sum(y - x for x, y in pieces)
        if left_out and windows:
            windows[-1]["void_ms"] = windows[-1].get("void_ms", 0) + left_out
        elif left_out:
            windows.append(dict(side.count(ev, a, a, []), models=list(models), void_ms=left_out))
    return windows


def read_lamp(args, from_ms):
    """The rows logged on the lamp since from_ms: times, scores and classes."""
    ssh = shlex.split(args.ssh or "ssh -o BatchMode=yes -o ConnectTimeout=15 orangepi@%s.local" % args.lamp)
    with open(SIDE) as f:
        code = f.read()
    r = subprocess.run(ssh + ["sudo -n python3 -I - rows %d" % from_ms],
                       input=code, capture_output=True, text=True, timeout=600)
    if r.returncode != 0:
        raise RuntimeError("wake_side: exit %d: %s" % (r.returncode, r.stderr.strip()[:300]))
    return json.loads(r.stdout.strip().splitlines()[-1])


def main(argv=None, read=read_lamp, saved=saved_until_ms):
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--lamp", required=True)
    p.add_argument("--ssh", help="the ssh command to the lamp (default: ssh -o BatchMode=yes orangepi@LAMP.local)")
    p.add_argument("--live", action="append", required=True, help="a live test's output folder (repeatable)")
    p.add_argument("--from", dest="from_", required=True, help="when this model's hours begin")
    p.add_argument("--to", help="when they end (default: open)")
    p.add_argument("--tally", required=True, help="the file of this model's reads")
    p.add_argument("--no-read", action="store_true", help="judge the tally without reading the lamp")
    p.add_argument("--json", action="store_true")
    args = p.parse_args(argv)
    try:
        from_ms = when(args.from_)
        to_ms = when(args.to) if args.to else 2 ** 62
    except ValueError as e:
        p.error(str(e))
    reads = read_tally(args.tally)
    if not args.no_read:
        since = max([from_ms] + [r["read_ms"] for r in reads])
        try:
            r = read(args, since)
        except (RuntimeError, OSError, ValueError, subprocess.SubprocessError) as e:
            print(str(e), file=sys.stderr)
            return 1
        reads.append(r)
        with open(args.tally, "a") as f:
            f.write(json.dumps(r) + "\n")
    t = total(judge(reads, args.live, from_ms, to_ms, saved(args.live)))
    v = verdict(t)
    print(json.dumps(dict(t, **v), indent=1) if args.json else table(t, v))
    return 0


if __name__ == "__main__":
    sys.exit(main())
