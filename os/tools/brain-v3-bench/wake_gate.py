#!/usr/bin/env python3
"""The wake candidate's go or no-go (the PM on #12233, 21 Dec 20:04): one run scores each model on three sets
at once and gives the verdict.

    wake_gate.py --pai-name BIN --models DIR --candidate installed=/abs/name.onnx --candidate c3=/abs/c3.onnx \
        --heldout HELDOUT_DIR --people WAKE_DATA_DIR --office OFFICE_DIR --exclusions EX.json \
        [--busy FILE,FILE] [--step-ms 10] [--json]

The sets:
- `--heldout DIR`: the held-out synthetic voices, one call a file (`*.wav`): training never saw them.
- `--people DIR`: the recording day's windows, as `wake_inputs.py` wrote them. People's calls are its
  `positives.tsv` rows from a person; the bench's played calls are those from the bench; near-misses are the
  `negatives.tsv` rows, the hearings the voice didn't call.
- `--office DIR`: the office's sound with no call in it, `*.wav` and a `starts.tsv` of
  FILE<TAB>first frame<TAB>last frame (Unix ms, the lamp's clock; the last may be left out for a WAV, whose
  length gives it), less `--exclusions` (`wake_exclude.py --json`). `--busy` names the files of a busy room.

Each model is run as `BIN check DIR --name-model MODEL --step-ms STEP FILE...` (#694). A call or a window is
heard when the model says the name was heard in it, or its highest score is at the bar (0.9). A false wake
is a hearing that began in the office's kept time. A hearing still going when its file ends is never said,
so a file can lose its last wake: keep the office's files long.

The bars (the PM, 21 Dec): at least 95% of calls heard, on the held-out voices and on people's calls, and at
most 1 false wake a day. The verdict is:
- no-go: a call set under 95%, or false wakes over 1 a day even at their 95% low;
- not shown: no held-out voices, no people's calls or no office sound, or too little office time to show 1
  a day at the 95% high (with no false wake, 72 h of kept time);
- go: neither.

A model already scored can be given instead of run, as for a dry run: `--scored NAME:SET=FILE`
(that set's `pai-name check` output) and `--given NAME:SET=HEARD/OF` (calls heard, without the files).
Numbers only: no sound leaves where it is, and none is played.
"""
import argparse
import json
import math
import os
import subprocess
import sys
import wave

HEARD_AT_LEAST, FALSE_A_DAY, BAR = 0.95, 1.0, 0.9
CALL_SETS = ("heldout", "people", "bench")
SETS = CALL_SETS + ("near", "office")
CHUNK = 200  # files to one pai-name check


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
        low, high = (mid, high) if cdf(mid) > alpha else (low, mid)
    return high


def poisson_low(k, alpha=0.05):
    """The 95% one-sided lower bound of a Poisson mean when k were seen."""
    if k == 0:
        return 0.0

    def tail(lam):  # P(X >= k)
        term = total = math.exp(-lam)
        for i in range(1, k):
            term *= lam / i
            total += term
        return 1 - total
    low, high = 0.0, float(k)
    for _ in range(100):
        mid = (low + high) / 2
        low, high = (mid, high) if tail(mid) < alpha else (low, mid)
    return low


def wilson_low(k, n, z=1.645):
    """The one-sided 95% lower bound of a share, as the Poisson bounds beside it are."""
    if not n:
        return None
    p = k / n
    d = 1 + z * z / n
    return (p + z * z / (2 * n) - z * math.sqrt(p * (1 - p) / n + z * z / (4 * n * n))) / d


def read_tsv(path):
    with open(path) as f:
        return [line.rstrip("\n").split("\t") for line in f if line.strip() and not line.startswith("#")]


def parse_check(text):
    """`pai-name check` output: {file: {"heard": [(began_s, score)], "highest": score}}, by the file's name."""
    out = {}
    for line in text.splitlines():
        r = line.split("\t")
        if len(r) < 4 or r[1] not in ("heard", "highest"):
            continue
        f = out.setdefault(os.path.basename(r[0]), {"heard": [], "highest": 0.0})
        if r[1] == "heard":
            f["heard"].append((float(r[2]), float(r[3])))
        else:
            f["highest"] = max(f["highest"], float(r[3]))
    return out


def run_check(pai_name, models, model, step_ms, files):
    out = []
    for i in range(0, len(files), CHUNK):
        out.append(subprocess.run([pai_name, "check", models, "--name-model", model, "--step-ms", str(step_ms)]
                                  + files[i:i + CHUNK], capture_output=True, text=True, check=True).stdout)
    return parse_check("".join(out))


def heard(said):
    return bool(said) and (bool(said["heard"]) or said["highest"] >= BAR)


def people_sets(folder):
    """{set: [file, ...]} from wake_inputs.py's lists."""
    sets = {"people": [], "bench": [], "near": []}
    for name, keep in (("positives.tsv", {"person": "people", "bench": "bench"}), ("negatives.tsv", {"person": "near"})):
        path = os.path.join(folder, name)
        if not os.path.exists(path):
            continue
        rows = read_tsv(path)
        head = rows[0]
        for r in rows[1:]:
            d = dict(zip(head, r))
            if d.get("source") in keep:
                sets[keep[d["source"]]].append(d["file"])
    return sets


def wav_ms(path):
    with wave.open(path) as w:
        return w.getnframes() * 1000 // w.getframerate()


def office_spans(folder):
    """{file: (first_ms, last_ms)} from starts.tsv, a WAV's length standing in for a last frame left out."""
    spans = {}
    for r in read_tsv(os.path.join(folder, "starts.tsv")):
        first = int(float(r[1]))
        if len(r) > 2 and r[2]:
            spans[r[0]] = (first, int(float(r[2])))
        else:
            spans[r[0]] = (first, first + wav_ms(os.path.join(folder, r[0])))
    return spans


def kept_ms(a, b, stretches):
    cut = sum(max(0, min(s1, b) - max(s0, a)) for s0, s1 in stretches)
    return (b - a) - cut


def score_calls(files, said):
    k = sum(heard(said.get(os.path.basename(f))) for f in files)
    return {"heard": k, "of": len(files)}


def score_office(spans, said, stretches, busy):
    out = {}
    for room in ("busy", "quiet"):
        files = [f for f in spans if (f in busy) == (room == "busy")]
        ms = sum(kept_ms(*spans[f], stretches) for f in files)
        wakes = 0
        for f in files:
            for began_s, _ in (said.get(f) or {"heard": []})["heard"]:
                at = spans[f][0] + began_s * 1000
                wakes += not any(a <= at < b for a, b in stretches)
        out[room] = {"false_wakes": wakes, "kept_hours": ms / 3.6e6}
    return out


def verdict(r):
    reasons, unshown = [], []
    for s, label in (("heldout", "held-out voices"), ("people", "people's calls")):
        c = r.get(s)
        if c is None or not c["of"]:
            unshown.append("no %s" % label)  # a bar not measured is not met (Reviewer 1 on #12255)
            continue
        if c["heard"] / c["of"] < HEARD_AT_LEAST:
            reasons.append("%s heard %d of %d, under 95%%" % (label, c["heard"], c["of"]))
    o = r.get("office")
    if o is None:
        unshown.append("no office sound")
    else:
        w = sum(x["false_wakes"] for x in o.values())
        h = sum(x["kept_hours"] for x in o.values())
        if h and poisson_low(w) / h * 24 > FALSE_A_DAY:
            reasons.append("%d false wakes in %.1f h kept, about %.0f a day (95%% low %.0f)" % (
                w, h, w / h * 24, poisson_low(w) / h * 24))
        elif not h or poisson_high(w) / h * 24 > FALSE_A_DAY:
            unshown.append("%.1f h of office time kept can't show 1 a day (95%% high %s)" % (
                h, ("%.1f a day" % (poisson_high(w) / h * 24)) if h else "none"))
    if reasons:
        return "no-go: " + "; ".join(reasons)
    if unshown:
        return "not shown: " + "; ".join(unshown)
    return "go"


def summary(r):
    """The JSON row: shares and rates beside the counts."""
    out = {}
    for s in CALL_SETS + ("near",):
        c = r.get(s)
        if c is not None:
            out[s] = dict(c, share=round(c["heard"] / c["of"], 3) if c["of"] else None,
                          share_95_low=round(wilson_low(c["heard"], c["of"]), 3) if c["of"] else None)
    o = r.get("office")
    if o is not None:
        w = sum(x["false_wakes"] for x in o.values())
        h = sum(x["kept_hours"] for x in o.values())
        out["office"] = {room: {"false_wakes": x["false_wakes"], "kept_hours": round(x["kept_hours"], 2),
                                "an_hour": round(x["false_wakes"] / x["kept_hours"], 2) if x["kept_hours"] else None,
                                "an_hour_95_high": (round(poisson_high(x["false_wakes"]) / x["kept_hours"], 2)
                                                    if x["kept_hours"] else None)}
                         for room, x in o.items()}
        out["office"]["a_day"] = round(w / h * 24, 1) if h else None
        out["office"]["a_day_95_low"] = round(poisson_low(w) / h * 24, 1) if h else None
        out["office"]["a_day_95_high"] = round(poisson_high(w) / h * 24, 1) if h else None
    out["verdict"] = verdict(r)
    return out


def markdown(rows):
    names = list(rows)

    def line(label, f):
        return "| %s | %s |" % (label, " | ".join(f(rows[n]) for n in names))

    def calls(s):
        def f(r):
            c = r.get(s)
            if c is None or not c["of"]:
                return "not measured"
            return "%d of %d (%.0f%%, 95%% low %.0f%%)" % (c["heard"], c["of"], 100 * c["share"], 100 * c["share_95_low"])
        return f

    def room(k):
        def f(r):
            o = r.get("office")
            if o is None:
                return "not measured"
            x = o[k]
            return "%d in %.2f h: **%s an hour** (95%% high %s)" % (x["false_wakes"], x["kept_hours"], x["an_hour"],
                                                                     x["an_hour_95_high"])
        return f

    out = ["| | %s |" % " | ".join(names), "|---|%s" % ("---|" * len(names))]
    out.append(line("held-out voices: calls heard at the bar", calls("heldout")))
    out.append(line("people's calls, the recording day", calls("people")))
    out.append(line("the bench's played calls, the recording day (no bar)", calls("bench")))
    out.append(line("people's near-misses it woke on (no bar)", calls("near")))
    for k in ("busy", "quiet"):
        out.append(line("office false wakes, %s room (kept h)" % k, room(k)))
    out.append(line("office false wakes, a day", lambda r: "not measured" if r.get("office") is None else
                    "%s (95%% low %s, high %s)" % (r["office"]["a_day"], r["office"]["a_day_95_low"],
                                                   r["office"]["a_day_95_high"])))
    out.append(line("**verdict** (≥ 95% heard, ≤ 1 a day)", lambda r: "**%s**" % r["verdict"]))
    return "\n".join(out)


def main(argv=None):
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--candidate", action="append", default=[], help="NAME=ABSOLUTE_MODEL_FILE, run on every set")
    p.add_argument("--pai-name", default="pai-name")
    p.add_argument("--models", help="the directory of melspectrogram.onnx and embedding_model.onnx")
    p.add_argument("--step-ms", type=int, default=10)
    p.add_argument("--heldout")
    p.add_argument("--people")
    p.add_argument("--office")
    p.add_argument("--exclusions")
    p.add_argument("--busy", default="", help="FILE,FILE: the office files of a busy room")
    p.add_argument("--scored", action="append", default=[], help="NAME:SET=FILE, pai-name check output already run")
    p.add_argument("--given", action="append", default=[], help="NAME:SET=HEARD/OF, calls heard without the files")
    p.add_argument("--json", action="store_true")
    args = p.parse_args(argv)

    files = {}
    if args.heldout:
        files["heldout"] = sorted(os.path.join(args.heldout, f) for f in os.listdir(args.heldout) if f.endswith(".wav"))
    if args.people:
        files.update({s: [os.path.join(args.people, f) for f in fs] for s, fs in people_sets(args.people).items()})
    spans, stretches = {}, []
    if args.office:
        spans = office_spans(args.office)
        files["office"] = [os.path.join(args.office, f) for f in spans]
        if args.exclusions:
            with open(args.exclusions) as f:
                stretches = [(a, b) for a, b, *_ in json.load(f)["left_out"]]
    busy = {b for b in args.busy.split(",") if b}

    said, given, names = {}, {}, []
    for item in args.candidate:
        name, model = item.split("=", 1)
        if not os.path.isabs(model) or not args.models:
            p.error("--candidate takes an absolute model file, and --models is needed to run it")
        names.append(name)
        # Set by set, so a file's name is never taken for another set's.
        said[name] = {s: run_check(args.pai_name, args.models, model, args.step_ms, fs) for s, fs in files.items() if fs}
    for item in args.scored:
        key, path = item.split("=", 1)
        name, s = key.split(":", 1)
        with open(path) as f:
            said.setdefault(name, {})[s] = parse_check(f.read())
        names.append(name)
    for item in args.given:
        key, frac = item.split("=", 1)
        name, s = key.split(":", 1)
        k, n = frac.split("/")
        given.setdefault(name, {})[s] = {"heard": int(k), "of": int(n)}
        names.append(name)
    if not names:
        p.error("no model: give --candidate, --scored or --given")

    rows = {}
    for name in dict.fromkeys(names):
        r = {}
        for s in SETS:
            out = said.get(name, {}).get(s)
            if s in given.get(name, {}):
                r[s] = given[name][s]
            elif out is None or s not in files:
                continue
            elif s == "office":
                r[s] = score_office(spans, out, stretches, busy)
            else:
                r[s] = score_calls(files[s], out)
        rows[name] = summary(r)
    print(json.dumps(rows, indent=1) if args.json else markdown(rows))
    return 0


if __name__ == "__main__":
    sys.exit(main())
