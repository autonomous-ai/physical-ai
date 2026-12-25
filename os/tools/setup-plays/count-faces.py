"""Join the page, recognition probes and dialogue checks for the same seed."""
import argparse
import json
import runpy
from collections import Counter
from pathlib import Path

parser = argparse.ArgumentParser()
parser.add_argument("artifacts", type=Path)
parser.add_argument("before", type=Path)
parser.add_argument("after", type=Path)
parser.add_argument("output", type=Path)
args = parser.parse_args()


def phones(file):
    rows = list(map(json.loads, file.read_text().splitlines()))
    assert len({r['n'] for r in rows}) == len(rows)
    return {r['n']: r for r in rows}


before, after = phones(args.before), phones(args.after)
talk = {}
reader = runpy.run_path(str(Path(__file__).resolve().parents[1] / "brain-v3-acceptance/check.py"))["read"]
for file in args.artifacts.rglob("cases.json"):
    data = json.loads(file.read_text())
    case, = data["cases"]
    n = int(data["seed"])
    assert n not in talk and 201 <= n <= 240
    log = file.with_name("check.log")
    lines = log.read_text().splitlines() if log.exists() else []
    probes = case.get("probes", [])
    visible = [p.split()[1] for p in probes if p.startswith("visible ")]
    visits = [i for i, p in enumerate(probes) if p == 'visible 1']
    reentry = probes[visits[-1]:] if visits and visible[-3:] == ['1', '0', '1'] else []
    name = case['name']
    matches = sum(name in p for p in reentry if p.startswith("probe "))
    assert name == before[n]['person'] == after[n]['person']
    assert case['group'] == before[n]['kind'] == after[n]['kind']
    # Keep the broad scene verdict separately from the requested name and guidance checks.
    failures = [l for l in lines if l.startswith("FAIL ") and ":" in l]
    far = []
    if case["group"] == "far":
        messages = reader(file.with_name("rec.jsonl"))
        focus = [m for m in messages if m.topic == "attention/focus"]
        for a in messages:
            if a.topic == "body/gaze_command" and 0 < (a.payload.get("face") or {}).get("size", 0) < .15:
                older = [m for m in focus if m.at_us <= a.at_us]
                newer = [m for m in focus if m.at_us > a.at_us]
                far.append((older[-1].payload.get("why"), newer[0].payload.get("why")))
    talk[n] = dict(visible=visible, return_matches=matches, scene_failures=failures,
                   far_aims=len(far), adjacent_called=sum('called' in pair for pair in far),
                   result=next((l for l in lines if l.startswith("CASE ")), "no result"),
                   end=lines[-1] if lines else "no log",
                   match_fields=sorted(set(p for p in reentry if p.startswith("match name=true"))),
                   tool=next((l for l in lines if l.startswith("Tools:")), ""),
                   words=next((l for l in lines if l.startswith("Replies:")), ""),
                   meeting=next((l for l in lines if l.startswith("Visible:")), ""))

rows = []
for n in range(201,241):
    row = dict(seed=n, original=before.get(n), changed=after.get(n), conversation=talk.get(n))
    c = talk.get(n, {})
    row['named'] = c.get('return_matches', 0) > 0
    row['conversation_ok'] = row['named'] and c.get("result", "").startswith('CASE ok ') and c.get("end", "").startswith("PASS ")
    row['name_and_reply'] = row['named'] and c.get("result", "").startswith("CASE ok ")
    for key in ['original', 'changed']:
        row[key+'_task'] = bool(row[key] and not row[key]['issues'] and row['name_and_reply'])
        row[key+'_ok'] = bool(row[key] and not row[key]['issues'] and row['conversation_ok'])
    rows.append(row)

args.output.write_text(''.join(json.dumps(row, ensure_ascii=False)+'\n' for row in rows))
for i, kind in enumerate(('direct','far','pair','later')):
    group = rows[i*10:(i+1)*10]
    print(kind, {key:sum(r[key] for r in group) for key in ('original_task','changed_task','named','original_ok','changed_ok')})
print('missing', [r['seed'] for r in rows if not all(r.get(k) for k in ('original','changed','conversation'))])
print('scene faults', Counter(line.split(':',1)[0] for r in rows if r['conversation'] for line in r['conversation']['scene_failures']))
