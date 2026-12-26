"""whole.py FOLDER [N...]: a play told whole, case by case: what was said and heard, whose light the ring was given, and each look a person could tell from the one before."""
import gzip, json, os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import read
folder, *which = sys.argv[1:]
film = read.Film(folder); rows = [json.loads(l) for l in gzip.open(f"{folder}/kept.jsonl.gz", "rt")]
for case in json.load(open(f"{folder}/cases.json"))["cases"]:
    if which and str(case["n"]) not in which or "void" in case: continue
    z = case["call"]; lines = []; was = {}
    for t, _, topic, v in rows:
        if not case["set"] - 0.5 <= t <= case["end"]: continue
        if topic == "light/show": r = v.get("request"); s = f"given: {r['claim']['source'] + ' ' + read.shade(r['light']) + (' ' + str((r.get('pattern') or {}).get('kind')) if r.get('pattern') else '') if r else 'the person ' + (read.shade(v['person']) if v.get('person') else '-')}"
        elif topic == "voice/state": s = f"voice: {v.get('state')}"
        elif topic in ("name/rising", "name/heard", "voice/heard"): s = f"{topic}: {v.get('text', '')!r}" if topic == "voice/heard" else topic; was.pop(topic, None)
        elif topic == "robot/outcome": s = f"outcome: {v.get('ask', v.get('id'))} {v.get('outcome')} {v.get('reason', '')}"
        else: continue
        if was.get(topic) != s: lines.append((t, s)); was[topic] = s
    last = None
    for t, p in film.between(case["set"] - 0.5, case["end"]):
        l = read.look(p, read.RING)
        if last is None or read.far(l, last) >= read.SEEN: lines.append((t, "RING   " + " ".join(f"{x:.0f}" for x in l) + f"  #{p[:6]}")); last = l
    print(f"== {case['n']} {case['kind']} {case['before']} on {case['light']} {case.get('mark') or ''} {case.get('act') or ''}")
    for t, s in sorted(lines): print(f"{t - z:+7.2f} {s}")
