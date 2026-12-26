#!/usr/bin/env python3
"""Every one of the nine flows, and every topic in them, over whole runs on a real lamp (a folder's bus.jsonl: {t, at, by, b}).
  whole-runs.py [--each FLOW] [--topics] OUTDIR…
Uses the chain.py beside it as it is. No word anybody said is printed."""
import collections, importlib.util, json, os, sys
HERE = os.environ.get("CHAIN", os.path.join(os.path.dirname(os.path.abspath(__file__)), "chain.py"))
spec = importlib.util.spec_from_file_location("chain", HERE); chain = importlib.util.module_from_spec(spec); spec.loader.exec_module(chain)
args = sys.argv[1:]; each = None
if "--each" in args: i = args.index("--each"); each = int(args[i + 1]); del args[i:i + 2]
topics = "--topics" in args; args = [a for a in args if a != "--topics"]
got = collections.defaultdict(list)
for folder in args:
    rows = []
    for line in open(os.path.join(folder, "bus.jsonl"), encoding="utf-8"):
        try: x = json.loads(line)
        except ValueError: continue
        if isinstance(x.get("b"), dict) and x.get("at"): rows.append(x)
    # `at` is the recorder's clock, the times inside a message are the lamp's own. Everything goes onto the lamp's: else a
    # call that begins at its line's `start_us` takes in everything said before it.
    apart = sorted(x["at"] * 1000 - x["b"]["at_us"] for x in rows if x["t"] in ("act/request", "act/turns", "act/progress", "call/verdict") and x["b"].get("at_us"))
    if not apart: print(folder, "has no message with the lamp's own clock: left out"); continue
    apart = apart[len(apart) // 20]
    told = [chain.Told(x["at"] * 1000 - apart, x["t"], x.get("by") or x.get("source"), x["b"]) for x in rows]
    bus = chain.Bus(told)
    for flow, cases in chain.cases_of(bus, None, bus.told[0].at_us).items():
        got[flow] += [(dict(case, id=f"{os.path.basename(folder)} {case['id']}"), chain.follow(flow, bus, case)) for case in cases]
for flow in chain.FLOWS:
    if got[flow]: chain.tell(flow, got[flow], each == flow)
if topics:
    score, flows = collections.defaultdict(collections.Counter), collections.defaultdict(set)
    for flow, results in got.items():
        for case, steps in results:
            for (_, names), (how, _) in zip(chain.FLOWS[flow][1], steps):
                for name in names.split(", "): score[name][how] += 1; flows[name].add(flow)
    print("\ntopic | right | by another program | not told by whom | wrong | not recorded | flows")
    for name, c in sorted(score.items(), key=lambda kv: (kv[1][chain.RIGHT] + kv[1][chain.OLD] + kv[1][chain.UNNAMED]) / max(1, sum(kv[1].values())), reverse=True):
        print(f"{name} | {c[chain.RIGHT]} | {c[chain.OLD]} | {c[chain.UNNAMED]} | {c[chain.WRONG]} | {c[chain.UNSEEN]} | {sorted(flows[name])}")
